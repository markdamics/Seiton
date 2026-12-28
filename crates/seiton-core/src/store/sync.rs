//! Exchanging changes with the user's other devices.
//!
//! Two devices are in sync after each has merged what [`Store::changes_since`]
//! gives on the other. How the changes travel is up to the caller.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

pub use super::changes::ItemKind;
use super::{
    SETTINGS_ID, Store,
    changes::{
        Changes, EXISTS, drop_deleted, event_from_fields, from_fields, is_live, load, put, saw,
        task_from_fields,
    },
    events::write_event,
    tasks::{index_task, write_step, write_task},
    write_calendar, write_list, write_mail, write_settings,
};
use crate::{DeviceId, Error, Result, Step, TaskId};

/// Goes up when devices could no longer understand each other's fields.
const FORMAT: u32 = 1;

/// The latest change a device has seen from every device.
pub type Seen = BTreeMap<DeviceId, i64>;

/// What one device knows and another doesn't.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Delta {
    pub format: u32,
    /// What the receiver must have seen already.
    pub since: Seen,
    /// What the receiver has seen once it merged this.
    pub until: Seen,
    pub fields: Vec<FieldChange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldChange {
    pub kind: ItemKind,
    pub item: Uuid,
    pub name: String,
    pub value: Value,
    pub stamp: i64,
    pub device: DeviceId,
}

type Item = (ItemKind, Uuid);

impl Store {
    pub fn device_id(&self) -> Result<DeviceId> {
        Ok(self
            .conn
            .query_row("SELECT device_id FROM this_device", [], |row| row.get(0))?)
    }

    /// What to ask another device's [`changes_since`](Self::changes_since) with.
    pub fn seen(&self) -> Result<Seen> {
        seen(&self.conn)
    }

    /// Everything that a device which has seen `since` is missing.
    pub fn changes_since(&self, since: &Seen) -> Result<Delta> {
        // Both queries must see the same state.
        let tx = self.conn.unchecked_transaction()?;
        let until = seen(&tx)?;
        let mut fields = Vec::new();
        let mut query = tx.prepare_cached(
            "SELECT kind, item_id, name, value, stamp FROM fields
             WHERE device = ?1 AND stamp > ?2 ORDER BY stamp",
        )?;
        for &device in until.keys() {
            let after = since.get(&device).copied().unwrap_or(0);
            let mut rows = query.query(params![device, after])?;
            while let Some(row) = rows.next()? {
                fields.push(FieldChange {
                    kind: ItemKind::from_name(&row.get::<_, String>(0)?)?,
                    item: uuid(row.get(1)?)?,
                    name: row.get(2)?,
                    value: serde_json::from_str(&row.get::<_, String>(3)?)?,
                    stamp: row.get(4)?,
                    device,
                });
            }
        }
        Ok(Delta {
            format: FORMAT,
            since: since.clone(),
            until,
            fields,
        })
    }

    /// Takes in another device's changes, all or none of them. The latest
    /// change to each field wins. Returns the kinds of items that changed.
    pub fn merge(&mut self, delta: &Delta) -> Result<BTreeSet<ItemKind>> {
        if delta.format != FORMAT {
            return Err(Error::OtherSyncFormat);
        }
        self.write(|changes| {
            let conn = changes.conn;
            let known = seen(conn)?;
            if delta
                .since
                .iter()
                .any(|(device, stamp)| known.get(device).is_none_or(|known| known < stamp))
            {
                return Err(Error::MissingChanges);
            }

            let mut touched = BTreeSet::new();
            for field in &delta.fields {
                if is_newer(conn, field)? {
                    let FieldChange {
                        kind,
                        item,
                        name,
                        value,
                        stamp,
                        device,
                    } = field;
                    put(conn, *kind, *item, name, value, *stamp, *device)?;
                    touched.insert((*kind, *item));
                }
            }
            for (&device, &stamp) in &delta.until {
                saw(conn, device, stamp)?;
            }
            for &(kind, id) in &touched {
                drop_deleted(conn, kind, id)?;
            }
            // What this fixes counts as a change made after the ones above.
            repair(&changes.next()?, &mut touched)?;
            apply(conn, &touched)?;
            Ok(touched
                .into_iter()
                .map(|(kind, _)| match kind {
                    ItemKind::Step => ItemKind::Task,
                    kind => kind,
                })
                .collect())
        })
    }
}

fn seen(conn: &Connection) -> Result<Seen> {
    let mut query = conn.prepare_cached("SELECT device, stamp FROM seen")?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn is_newer(conn: &Connection, field: &FieldChange) -> Result<bool> {
    let current: Option<(i64, DeviceId)> = conn
        .prepare_cached(
            "SELECT stamp, device FROM fields WHERE kind = ?1 AND item_id = ?2 AND name = ?3",
        )?
        .query_row(
            params![field.kind.name(), field.item.to_string(), field.name],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(current.is_none_or(|current| (field.stamp, field.device) > current))
}

/// Settles what two devices did to items that belong together, when one of
/// them deleted something that the other one used.
///
/// Every device that notices does the same, so they still end up equal.
fn repair(changes: &Changes, touched: &mut BTreeSet<Item>) -> Result<()> {
    let conn = changes.conn;
    let mut queue: Vec<Item> = touched.iter().copied().collect();
    while let Some((kind, id)) = queue.pop() {
        if !is_live(conn, kind, id)? {
            queue.extend(children(conn, kind, id)?);
            continue;
        }
        let fields = load(conn, kind, id)?;
        let refers_to = |value: Option<&Value>| -> Result<Option<Uuid>> {
            value
                .and_then(Value::as_str)
                .map(|id| uuid(id.to_owned()))
                .transpose()
        };
        // Parts of a deleted whole go with it.
        let whole = match kind {
            ItemKind::Step => refers_to(fields.get("task_id"))?.map(|id| (ItemKind::Task, id)),
            ItemKind::Event => refers_to(fields.get("replaces").and_then(|r| r.get("series")))?
                .map(|id| (ItemKind::Event, id)),
            _ => None,
        };
        if let Some((whole_kind, whole)) = whole
            && !is_live(conn, whole_kind, whole)?
        {
            changes.forget(kind, id)?;
            touched.insert((kind, id));
            queue.push((kind, id));
            continue;
        }
        // A deleted list or calendar returns if something is still in it.
        let holder = match kind {
            ItemKind::Task => refers_to(fields.get("list_id"))?.map(|id| (ItemKind::List, id)),
            ItemKind::Event => {
                refers_to(fields.get("calendar_id"))?.map(|id| (ItemKind::Calendar, id))
            }
            _ => None,
        };
        if let Some((holder_kind, holder)) = holder
            && !is_live(conn, holder_kind, holder)?
        {
            changes.set(holder_kind, holder, EXISTS, &json!(true))?;
            touched.insert((holder_kind, holder));
        }
        if kind == ItemKind::Task
            && let Some(mail) = refers_to(fields.get("mail_id"))?
            && !is_live(conn, ItemKind::Mail, mail)?
        {
            changes.set(kind, id, "mail_id", &Value::Null)?;
            touched.insert((kind, id));
        }
    }
    Ok(())
}

/// The items that referred to this one before the merge.
fn children(conn: &Connection, kind: ItemKind, id: Uuid) -> Result<Vec<Item>> {
    let (kind, sql) = match kind {
        ItemKind::Calendar => (
            ItemKind::Event,
            "SELECT id FROM events WHERE calendar_id = ?1",
        ),
        ItemKind::Event => (
            ItemKind::Event,
            "SELECT id FROM events WHERE series_id = ?1",
        ),
        ItemKind::List => (ItemKind::Task, "SELECT id FROM tasks WHERE list_id = ?1"),
        ItemKind::Mail => (ItemKind::Task, "SELECT id FROM tasks WHERE mail_id = ?1"),
        ItemKind::Task => (ItemKind::Step, "SELECT id FROM steps WHERE task_id = ?1"),
        ItemKind::Settings | ItemKind::Step => return Ok(Vec::new()),
    };
    conn.prepare_cached(sql)?
        .query_and_then([id.to_string()], |row| Ok((kind, uuid(row.get(0)?)?)))?
        .collect()
}

/// Brings the other tables in line with the fields of these items.
fn apply(conn: &Connection, items: &BTreeSet<Item>) -> Result<()> {
    // Items can arrive before the ones they refer to. This lasts until the
    // end of the transaction.
    conn.pragma_update(None, "defer_foreign_keys", true)?;
    let mut tasks = BTreeSet::new();
    let mut deleted = Vec::new();
    for &(kind, id) in items {
        if kind == ItemKind::Settings {
            write_settings(conn, &load(conn, kind, SETTINGS_ID)?)?;
            continue;
        }
        if !is_live(conn, kind, id)? {
            deleted.push((kind, id));
            continue;
        }
        let fields = load(conn, kind, id)?;
        match kind {
            ItemKind::Settings => {}
            ItemKind::Calendar => write_calendar(conn, &from_fields(id, fields)?)?,
            ItemKind::List => write_list(conn, &from_fields(id, fields)?)?,
            ItemKind::Mail => write_mail(conn, &from_fields(id, fields)?)?,
            ItemKind::Event => write_event(conn, &event_from_fields(id, fields)?)?,
            ItemKind::Task => {
                write_task(conn, &task_from_fields(id, fields)?)?;
                tasks.insert(TaskId(id));
            }
            ItemKind::Step => {
                #[derive(Deserialize)]
                struct Place {
                    task_id: TaskId,
                    position: usize,
                }
                let place: Place = from_fields(id, fields.clone())?;
                let step: Step = from_fields(id, fields)?;
                write_step(conn, place.task_id, place.position, &step)?;
                tasks.insert(place.task_id);
            }
        }
    }
    // Only now, because deleting a list also deletes the rows of its tasks,
    // and some of those may just have been moved to another list.
    for (kind, id) in deleted.into_iter().rev() {
        let table = match kind {
            ItemKind::Settings => continue,
            ItemKind::Calendar => "calendars",
            ItemKind::List => "lists",
            ItemKind::Mail => "mail",
            ItemKind::Event => "events",
            ItemKind::Task => "tasks",
            ItemKind::Step => {
                let task: Option<TaskId> = conn
                    .prepare_cached("SELECT task_id FROM steps WHERE id = ?1")?
                    .query_row([id.to_string()], |row| row.get(0))
                    .optional()?;
                tasks.extend(task);
                "steps"
            }
        };
        conn.prepare_cached(&format!("DELETE FROM {table} WHERE id = ?1"))?
            .execute([id.to_string()])?;
    }
    for task in tasks {
        index_task(conn, task)?;
    }
    Ok(())
}

fn uuid(text: String) -> Result<Uuid> {
    text.parse()
        .map_err(|_| Error::Invalid("a synced item has an invalid id"))
}
