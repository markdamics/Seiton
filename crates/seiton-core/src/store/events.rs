use std::collections::{HashMap, HashSet};

use jiff::{SignedDuration, Timestamp, ToSpan, civil::DateTime, tz::TimeZone};
use rusqlite::{Connection, Params, Row, params};

use super::{
    Store,
    changes::{Changes, ItemKind, event_to_fields},
    search,
    sql::{repeat_from_row, repeat_to_columns, seconds, zone_from_text, zone_to_text},
};
use crate::{
    Error, Event, EventId, EventTime, Interval, Occurrence, Replaces, Result, model::ItemId,
};

/// All-day events start up to 14 hours from their UTC date, depending on where
/// the user is. Look this much further, then check exactly.
const MARGIN_SECONDS: i64 = 24 * 60 * 60;

impl Store {
    pub fn event(&self, id: EventId) -> Result<Option<Event>> {
        Ok(load_events(&self.conn, "id = ?1", [id])?.pop())
    }

    /// Adds the event, or replaces it if it is already stored. For an edit in
    /// an app, use [`update_event`](Self::update_event).
    ///
    /// To change one occurrence of a repeating event, save a new event with
    /// `replaces` set. Its id is ignored, because it depends on the occurrence.
    ///
    /// Returns the id under which the event is stored.
    pub fn save_event(&mut self, event: &Event) -> Result<EventId> {
        self.write(|changes| save_event(changes, event))
    }

    /// Deletes the event. For a repeating one, that is every occurrence.
    pub fn delete_event(&mut self, id: EventId) -> Result<()> {
        self.write(|changes| delete_event(changes, id))
    }

    /// Deletes one occurrence and keeps the rest of a repeating event.
    pub fn cancel_occurrence(&mut self, occurrence: &Occurrence) -> Result<()> {
        let original_start = occurrence.original_start();
        let event = &occurrence.event;
        let series = event.replaces.as_ref().map_or(event.id, |r| r.series);
        self.write(|changes| {
            let conn = changes.conn;
            if let Some(stored) = load_events(conn, "id = ?1", [event.id])?.pop()
                && stored.repeat.is_none()
            {
                delete_event(changes, event.id)?;
            }
            if let Some(mut stored) = load_events(conn, "id = ?1", [series])?.pop()
                && let Some(repeat) = &mut stored.repeat
                && !repeat.except.contains(&original_start)
            {
                repeat.except.push(original_start);
                save_event(changes, &stored)?;
            }
            Ok(())
        })
    }

    /// Everything that happens in some part of `range`, in order. `tz` is
    /// where the user is. All-day events come first among equal starts.
    pub fn occurrences(&self, range: Interval, tz: &TimeZone) -> Result<Vec<Occurrence>> {
        let events = load_events(
            &self.conn,
            "starts_at < ?2 AND (ends_at >= ?1 OR repeat_rule IS NOT NULL)",
            [
                seconds(range.start) - MARGIN_SECONDS,
                seconds(range.end) + MARGIN_SECONDS,
            ],
        )?;
        let replaced = self.replaced_starts()?;
        let none = HashSet::new();

        let mut found = Vec::new();
        for event in events {
            let times = if let Some(repeat) = &event.repeat {
                let zone = match &event.time {
                    EventTime::Timed { start, .. } => start.time_zone(),
                    EventTime::AllDay { .. } => tz,
                };
                // Compare on the wall clock first, with a day to spare, because
                // that is much cheaper than placing every start in a time zone.
                let length = event.time.rough_length();
                let from = zone
                    .to_datetime(range.start)
                    .saturating_sub(length + SignedDuration::from_hours(24));
                let to = zone.to_datetime(range.end).saturating_add(1.day());
                let replaced = replaced.get(&event.id).unwrap_or(&none);
                repeat
                    .starts(event.time.local_start(), zone)?
                    .take_while(|start| *start < to)
                    .filter(|start| *start >= from && !replaced.contains(start))
                    .map(|start| event.time.moved_to(start))
                    .collect::<Result<Vec<_>>>()?
            } else {
                vec![event.time.clone()]
            };
            for time in times {
                let interval = time.interval(tz)?;
                if interval.overlaps(&range) {
                    let event = event.clone();
                    found.push((interval, Occurrence { event, time }));
                }
            }
        }
        found.sort_by(|(a, x), (b, y)| {
            let timed = |o: &Occurrence| matches!(o.time, EventTime::Timed { .. });
            (a.start, timed(x), a.end, &x.event.title).cmp(&(
                b.start,
                timed(y),
                b.end,
                &y.event.title,
            ))
        });
        Ok(found
            .into_iter()
            .map(|(_, occurrence)| occurrence)
            .collect())
    }

    /// The occurrence that is going on or comes next. If all are over, it is the
    /// last one. `None` if there is no such event, or if every occurrence was
    /// cancelled or replaced.
    pub fn next_occurrence(
        &self,
        id: EventId,
        now: Timestamp,
        tz: &TimeZone,
    ) -> Result<Option<Occurrence>> {
        let Some(event) = self.event(id)? else {
            return Ok(None);
        };
        let Some(repeat) = &event.repeat else {
            let time = event.time.clone();
            return Ok(Some(Occurrence { event, time }));
        };
        let zone = match &event.time {
            EventTime::Timed { start, .. } => start.time_zone(),
            EventTime::AllDay { .. } => tz,
        };
        let replaced = self.replaced_starts()?.remove(&id).unwrap_or_default();
        // As in `occurrences`, first compare on the wall clock.
        let length = event.time.rough_length();
        let surely_over = zone
            .to_datetime(now)
            .saturating_sub(length + SignedDuration::from_hours(24));
        let mut last = None;
        for start in repeat.starts(event.time.local_start(), zone)? {
            if replaced.contains(&start) {
                continue;
            }
            last = Some(start);
            if start >= surely_over && event.time.moved_to(start)?.interval(tz)?.end > now {
                break;
            }
        }
        let time = last.map(|start| event.time.moved_to(start)).transpose()?;
        Ok(time.map(|time| Occurrence { event, time }))
    }

    fn replaced_starts(&self) -> Result<HashMap<EventId, HashSet<DateTime>>> {
        let mut query = self.conn.prepare_cached(
            "SELECT series_id, original_start FROM events WHERE series_id IS NOT NULL",
        )?;
        let mut rows = query.query([])?;
        let mut starts: HashMap<EventId, HashSet<DateTime>> = HashMap::new();
        while let Some(row) = rows.next()? {
            let start: String = row.get(1)?;
            starts
                .entry(row.get(0)?)
                .or_default()
                .insert(start.parse()?);
        }
        Ok(starts)
    }
}

pub(super) fn save_event(changes: &Changes, event: &Event) -> Result<EventId> {
    let mut event = event.clone();
    if let Some(replaces) = &event.replaces {
        event.id = EventId::for_occurrence(replaces);
    }
    write_event(changes.conn, &event)?;
    changes.record(ItemKind::Event, event.id.0, &event_to_fields(&event)?)?;
    Ok(event.id)
}

pub(super) fn delete_event(changes: &Changes, id: EventId) -> Result<()> {
    for replacing in load_events(changes.conn, "series_id = ?1", [id])? {
        changes.forget(ItemKind::Event, replacing.id.0)?;
    }
    changes.forget(ItemKind::Event, id.0)?;
    changes
        .conn
        .execute("DELETE FROM events WHERE id = ?1", [id])?;
    Ok(())
}

pub(super) fn load_events(
    conn: &Connection,
    filter: &str,
    params: impl Params,
) -> Result<Vec<Event>> {
    let mut query = conn.prepare_cached(&format!("SELECT * FROM events WHERE {filter}"))?;
    query.query_and_then(params, event_from_row)?.collect()
}

fn event_from_row(row: &Row) -> Result<Event> {
    let start: DateTime = row.get::<_, String>("start_local")?.parse()?;
    let zone: Option<String> = row.get("zone")?;
    let zone = zone.as_deref().map(zone_from_text).transpose()?;
    let time = event_time(start, zone, row.get("length")?)?;
    let original_start: Option<String> = row.get("original_start")?;
    let replaces = match (row.get("series_id")?, original_start) {
        (Some(series), Some(start)) => Some(Replaces {
            series,
            original_start: start.parse()?,
        }),
        _ => None,
    };
    Ok(Event {
        id: row.get("id")?,
        calendar_id: row.get("calendar_id")?,
        title: row.get("title")?,
        notes: row.get("notes")?,
        location: row.get("location")?,
        time,
        repeat: repeat_from_row(row)?,
        reminders: serde_json::from_str(&row.get::<_, String>("reminders")?)?,
        replaces,
    })
}

/// `length` is in minutes, or in days without a zone.
pub(super) fn event_time(
    start: DateTime,
    zone: Option<TimeZone>,
    length: u32,
) -> Result<EventTime> {
    Ok(match zone {
        Some(zone) => EventTime::Timed {
            start: start.to_zoned_datetime(zone)?,
            minutes: length,
        },
        None => EventTime::AllDay {
            start: start.date(),
            days: length,
        },
    })
}

/// Only the row itself. Use [`save_event`] for changes made on this device.
pub(super) fn write_event(conn: &Connection, event: &Event) -> Result<()> {
    if event.replaces.is_some() && event.repeat.is_some() {
        return Err(Error::Invalid("a replaced occurrence can't repeat itself"));
    }
    let (zone, length) = match &event.time {
        EventTime::Timed { start, minutes } => (Some(zone_to_text(start.time_zone())?), minutes),
        EventTime::AllDay { days, .. } => (None, days),
    };
    let rough = event.time.interval(&TimeZone::UTC)?;
    let (rule, except) = repeat_to_columns(event.repeat.as_ref())?;
    conn.execute(
        "INSERT INTO events
                (id, calendar_id, title, notes, location, start_local, zone, length, starts_at,
                 ends_at, repeat_rule, repeat_except, reminders, series_id, original_start)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
             ON CONFLICT (id) DO UPDATE SET
                calendar_id = excluded.calendar_id, title = excluded.title,
                notes = excluded.notes, location = excluded.location,
                start_local = excluded.start_local, zone = excluded.zone,
                length = excluded.length, starts_at = excluded.starts_at,
                ends_at = excluded.ends_at, repeat_rule = excluded.repeat_rule,
                repeat_except = excluded.repeat_except, reminders = excluded.reminders,
                series_id = excluded.series_id, original_start = excluded.original_start",
        params![
            event.id,
            event.calendar_id,
            event.title,
            event.notes,
            event.location,
            event.time.local_start().to_string(),
            zone,
            length,
            seconds(rough.start),
            seconds(rough.end),
            rule,
            except,
            serde_json::to_string(&event.reminders)?,
            event.replaces.as_ref().map(|r| r.series),
            event
                .replaces
                .as_ref()
                .map(|r| r.original_start.to_string()),
        ],
    )?;
    let body = [&*event.location, &*event.notes].join("\n");
    search::index(conn, ItemId::Event(event.id), &event.title, &body)
}
