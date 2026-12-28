//! Records who changed which field when, so that devices can be synced.
//!
//! Every write to the store goes through [`Changes`]. A deleted item keeps its
//! `exists` field, so that no other device brings it back.

use std::collections::BTreeMap;

use jiff::{Timestamp, civil::DateTime};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    events::event_time,
    sql::{zone_from_text, zone_to_text},
};
use crate::{DeviceId, Error, Event, EventTime, Result, Step, Task, TaskId};

pub type Fields = BTreeMap<String, Value>;

pub const EXISTS: &str = "exists";
/// Cancelled occurrences are a field each, so that cancelling two of them on
/// two devices keeps both.
pub const EXCEPT: &str = "except:";

/// In the order in which they refer to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Settings,
    Calendar,
    List,
    Mail,
    Event,
    Task,
    Step,
}

impl ItemKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Calendar => "calendar",
            Self::List => "list",
            Self::Mail => "mail",
            Self::Event => "event",
            Self::Task => "task",
            Self::Step => "step",
        }
    }

    pub fn from_name(name: &str) -> Result<Self> {
        Ok(serde_json::from_value(name.into())?)
    }
}

/// One change to the store, which may touch several items.
pub struct Changes<'a> {
    pub conn: &'a Connection,
    now: Timestamp,
    device: DeviceId,
    /// A hybrid logical clock: milliseconds in the upper 48 bits, and a
    /// counter in the lower 16. It is later than every change seen before,
    /// even those from a device whose clock is ahead.
    stamp: i64,
}

impl<'a> Changes<'a> {
    pub fn start(conn: &'a Connection, now: Timestamp) -> Result<Self> {
        let device = conn.query_row("SELECT device_id FROM this_device", [], |row| row.get(0))?;
        let last: i64 = conn.query_row("SELECT coalesce(max(stamp), 0) FROM seen", [], |row| {
            row.get(0)
        })?;
        let after_last = last
            .checked_add(1)
            .ok_or(Error::Invalid("a device's clock is impossibly far ahead"))?;
        Ok(Self {
            conn,
            now,
            device,
            stamp: after_last.max(now.as_millisecond().max(0) << 16),
        })
    }

    /// A later change in the same transaction.
    pub fn next(&self) -> Result<Self> {
        Self::start(self.conn, self.now)
    }

    /// Notes what is new or different in an item that was saved.
    pub fn record(&self, kind: ItemKind, id: Uuid, fields: &Fields) -> Result<()> {
        let before = load(self.conn, kind, id)?;
        if !exists(&before) {
            self.set(kind, id, EXISTS, &json!(true))?;
        }
        for (name, value) in fields {
            if before.get(name) != Some(value) {
                self.set(kind, id, name, value)?;
            }
        }
        for (name, value) in &before {
            if name.starts_with(EXCEPT) && !fields.contains_key(name) && *value == json!(true) {
                self.set(kind, id, name, &json!(false))?;
            }
        }
        Ok(())
    }

    pub fn set(&self, kind: ItemKind, id: Uuid, name: &str, value: &Value) -> Result<()> {
        put(self.conn, kind, id, name, value, self.stamp, self.device)?;
        saw(self.conn, self.device, self.stamp)
    }

    /// Notes that an item was deleted. Does nothing if it already was.
    pub fn forget(&self, kind: ItemKind, id: Uuid) -> Result<()> {
        if is_live(self.conn, kind, id)? {
            self.set(kind, id, EXISTS, &json!(false))?;
            drop_deleted(self.conn, kind, id)?;
        }
        Ok(())
    }
}

pub fn load(conn: &Connection, kind: ItemKind, id: Uuid) -> Result<Fields> {
    let mut query =
        conn.prepare_cached("SELECT name, value FROM fields WHERE kind = ?1 AND item_id = ?2")?;
    query
        .query_and_then(params![kind.name(), id.to_string()], |row| {
            let value: String = row.get(1)?;
            Ok((row.get(0)?, serde_json::from_str(&value)?))
        })?
        .collect()
}

pub fn put(
    conn: &Connection,
    kind: ItemKind,
    id: Uuid,
    name: &str,
    value: &Value,
    stamp: i64,
    device: DeviceId,
) -> Result<()> {
    conn.prepare_cached(
        "INSERT OR REPLACE INTO fields (kind, item_id, name, value, stamp, device)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?
    .execute(params![
        kind.name(),
        id.to_string(),
        name,
        value.to_string(),
        stamp,
        device
    ])?;
    Ok(())
}

pub fn saw(conn: &Connection, device: DeviceId, stamp: i64) -> Result<()> {
    conn.prepare_cached(
        "INSERT INTO seen (device, stamp) VALUES (?1, ?2)
         ON CONFLICT (device) DO UPDATE SET stamp = max(stamp, excluded.stamp)",
    )?
    .execute(params![device, stamp])?;
    Ok(())
}

pub fn exists(fields: &Fields) -> bool {
    fields.get(EXISTS) == Some(&json!(true))
}

pub fn is_live(conn: &Connection, kind: ItemKind, id: Uuid) -> Result<bool> {
    let value: Option<String> = conn
        .prepare_cached(
            "SELECT value FROM fields WHERE kind = ?1 AND item_id = ?2 AND name = 'exists'",
        )?
        .query_row(params![kind.name(), id.to_string()], |row| row.get(0))
        .optional()?;
    Ok(value.as_deref() == Some("true"))
}

/// Drops what an item held when it was deleted. Later changes stay: another
/// device may have brought the item back without knowing about them.
///
/// Lists and calendars are only a name and a color, and are kept in case
/// something turns out to be in them.
pub fn drop_deleted(conn: &Connection, kind: ItemKind, id: Uuid) -> Result<()> {
    if matches!(
        kind,
        ItemKind::List | ItemKind::Calendar | ItemKind::Settings
    ) {
        return Ok(());
    }
    conn.prepare_cached(
        "DELETE FROM fields
         WHERE kind = ?1 AND item_id = ?2 AND name <> 'exists' AND (stamp, device) <= (
            SELECT stamp, device FROM fields
            WHERE kind = ?1 AND item_id = ?2 AND name = 'exists' AND value = 'false'
         )",
    )?
    .execute(params![kind.name(), id.to_string()])?;
    Ok(())
}

/// The fields of an item are those of its JSON form, except where a comment
/// below says otherwise.
pub fn to_fields(item: &impl Serialize) -> Result<Fields> {
    let mut fields: Fields = serde_json::from_value(serde_json::to_value(item)?)?;
    fields.remove("id");
    if let Some(Value::Object(mut repeat)) = fields.remove("repeat") {
        for start in repeat
            .remove("except")
            .iter()
            .flat_map(Value::as_array)
            .flatten()
        {
            if let Some(start) = start.as_str() {
                fields.insert(format!("{EXCEPT}{start}"), json!(true));
            }
        }
        fields.insert("repeat".into(), repeat.remove("rule").unwrap_or_default());
    }
    Ok(fields)
}

pub fn from_fields<T: DeserializeOwned>(id: Uuid, mut fields: Fields) -> Result<T> {
    let except: Vec<_> = fields
        .iter()
        .filter(|(_, value)| **value == json!(true))
        .filter_map(|(name, _)| name.strip_prefix(EXCEPT))
        .map(str::to_owned)
        .collect();
    if let Some(rule) = fields.get_mut("repeat")
        && !rule.is_null()
    {
        *rule = json!({ "rule": rule.take(), "except": except });
    }
    fields.insert("id".into(), json!(id));
    Ok(serde_json::from_value(serde_json::to_value(fields)?)?)
}

/// Steps are items of their own, so that ticking two of them on two devices
/// keeps both.
pub fn task_to_fields(task: &Task) -> Result<Fields> {
    let mut fields = to_fields(task)?;
    fields.remove("steps");
    // Without a rule there is nothing to cancel, but the field must be there.
    fields.entry("repeat".into()).or_default();
    Ok(fields)
}

/// Leaves `steps` empty.
pub fn task_from_fields(id: Uuid, mut fields: Fields) -> Result<Task> {
    fields.insert("steps".into(), json!([]));
    from_fields(id, fields)
}

pub fn step_to_fields(task: TaskId, position: usize, step: &Step) -> Result<Fields> {
    let mut fields = to_fields(step)?;
    fields.insert("task_id".into(), json!(task));
    fields.insert("position".into(), json!(position));
    Ok(fields)
}

#[derive(Serialize, Deserialize)]
struct StoredTime {
    start: DateTime,
    zone: Option<String>,
    length: u32,
}

/// The time is stored like in the database, without an offset from UTC. That
/// could be wrong on a device with other time zone data.
pub fn event_to_fields(event: &Event) -> Result<Fields> {
    let (zone, length) = match &event.time {
        EventTime::Timed { start, minutes } => (Some(zone_to_text(start.time_zone())?), *minutes),
        EventTime::AllDay { days, .. } => (None, *days),
    };
    let time = StoredTime {
        start: event.time.local_start(),
        zone,
        length,
    };
    let mut fields = to_fields(event)?;
    fields.entry("repeat".into()).or_default();
    fields.insert("time".into(), serde_json::to_value(time)?);
    Ok(fields)
}

pub fn event_from_fields(id: Uuid, mut fields: Fields) -> Result<Event> {
    let time: StoredTime = serde_json::from_value(fields.remove("time").unwrap_or_default())?;
    let zone = time.zone.as_deref().map(zone_from_text).transpose()?;
    let time = event_time(time.start, zone, time.length)?;
    fields.insert("time".into(), serde_json::to_value(time)?);
    from_fields(id, fields)
}
