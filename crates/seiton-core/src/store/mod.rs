//! The local database. Each device has its own.

mod changes;
mod edits;
mod events;
mod plan;
mod reminders;
mod search;
mod sql;
mod sync;
mod tasks;

use std::{path::Path, time::Duration};

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::{
    Calendar, CalendarId, DeviceId, Error, Event, ListId, Mail, MailId, Result, Settings, Task,
    TaskList, model::ItemId,
};
use changes::{Changes, Fields, to_fields};
use sql::{seconds, timestamp};
use uuid::Uuid;

pub use reminders::DueReminder;
pub use search::{SearchHit, SearchKind};
pub use sync::{Delta, FieldChange, ItemKind, Seen};

/// Each entry moves the database up one version. Never change one that has
/// been released: add another.
const MIGRATIONS: &[&str] = &[
    include_str!("001_initial.sql"),
    include_str!("002_changes.sql"),
    include_str!("003_planned_day.sql"),
];

/// There is only one set of settings.
const SETTINGS_ID: Uuid = Uuid::nil();

/// A list that was deleted, with its tasks, to undo that.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeletedList {
    pub list: TaskList,
    pub tasks: Vec<Task>,
}

/// A calendar that was deleted, with its events, to undo that.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeletedCalendar {
    pub calendar: Calendar,
    pub events: Vec<Event>,
}

pub struct Store {
    conn: Connection,
    clock: Box<dyn Fn() -> Timestamp + Send>,
}

impl Store {
    /// Opens the database at `path`, creating or upgrading it if needed. The
    /// folder must exist.
    ///
    /// `clock` gives the current time, which is normally `Timestamp::now`. When
    /// two devices change the same thing, the later change wins.
    pub fn open(
        path: impl AsRef<Path>,
        clock: impl Fn() -> Timestamp + Send + 'static,
    ) -> Result<Self> {
        let conn = Connection::open(path)?;
        // Lets the CLI read while seitond writes.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::prepare(conn, clock)
    }

    /// A database that is gone when dropped, for tests and previews.
    pub fn open_in_memory(clock: impl Fn() -> Timestamp + Send + 'static) -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?, clock)
    }

    fn prepare(
        mut conn: Connection,
        clock: impl Fn() -> Timestamp + Send + 'static,
    ) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut conn, MIGRATIONS)?;
        let now = clock();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !tx.query_row("SELECT EXISTS (SELECT 1 FROM this_device)", [], |row| {
            row.get(0)
        })? {
            tx.execute(
                "INSERT INTO this_device (id, device_id) VALUES (1, ?1)",
                [DeviceId::new()],
            )?;
            // A restored backup has its record of changes already. Recording
            // it again would make old settings look newer than they are.
            if !tx.query_row("SELECT EXISTS (SELECT 1 FROM seen)", [], |row| row.get(0))? {
                record_everything(&Changes::start(&tx, now)?)?;
            }
        }
        tx.commit()?;
        Ok(Self {
            conn,
            clock: Box::new(clock),
        })
    }

    /// Writes a copy of the whole database to `path`, where there must not be a
    /// file yet. The copy has no device id, so it gets a new one when it is
    /// opened. Two databases must never make changes under the same id.
    pub fn back_up(&self, path: &Path) -> Result<()> {
        let name = path
            .to_str()
            .ok_or(Error::Invalid("the path of the backup isn't valid text"))?;
        self.conn.execute("VACUUM INTO ?1", [name])?;
        let copy = Connection::open(path)?;
        // Otherwise a crash could leave a second file behind.
        copy.pragma_update(None, "journal_mode", "MEMORY")?;
        copy.execute("DELETE FROM this_device", [])?;
        Ok(())
    }

    /// Runs `change` in a transaction. Everything that changes synced data must
    /// go through here, and be recorded.
    fn write<T>(&mut self, change: impl FnOnce(&Changes) -> Result<T>) -> Result<T> {
        let now = (self.clock)();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = change(&Changes::start(&tx, now)?)?;
        tx.commit()?;
        Ok(result)
    }

    pub fn settings(&self) -> Result<Settings> {
        load_settings(&self.conn)
    }

    /// Replaces all settings. For an edit in an app, use
    /// [`update_settings`](Self::update_settings).
    pub fn save_settings(&mut self, settings: &Settings) -> Result<()> {
        self.write(|changes| save_settings(changes, &load_settings(changes.conn)?, settings))
    }

    pub fn calendars(&self) -> Result<Vec<Calendar>> {
        load_calendars(&self.conn)
    }

    /// Adds the calendar, or replaces it. For an edit in an app, use
    /// [`update_calendar`](Self::update_calendar).
    pub fn save_calendar(&mut self, calendar: &Calendar) -> Result<()> {
        self.write(|changes| save_calendar(changes, calendar))
    }

    /// Also deletes the calendar's events. Returns all of it, for
    /// [`restore_calendar`](Self::restore_calendar), or `None` if there is no
    /// such calendar.
    pub fn delete_calendar(&mut self, id: CalendarId) -> Result<Option<DeletedCalendar>> {
        self.write(|changes| {
            let calendars = load_calendars(changes.conn)?;
            let Some(calendar) = calendars.into_iter().find(|c| c.id == id) else {
                return Ok(None);
            };
            // A replaced occurrence refers to its series, which comes first.
            let filter = "calendar_id = ?1 ORDER BY series_id IS NOT NULL";
            let mut events = events::load_events(changes.conn, filter, [id])?;
            // Occurrences go with their series, even from another calendar.
            let series: Vec<_> = events.iter().map(|event| event.id).collect();
            for series in series {
                for event in events::load_events(changes.conn, "series_id = ?1", [series])? {
                    if event.calendar_id != id {
                        events.push(event);
                    }
                }
            }
            for event in &events {
                events::delete_event(changes, event.id)?;
            }
            changes.forget(ItemKind::Calendar, id.0)?;
            changes
                .conn
                .execute("DELETE FROM calendars WHERE id = ?1", [id])?;
            Ok(Some(DeletedCalendar { calendar, events }))
        })
    }

    /// Brings back a calendar and what was in it.
    pub fn restore_calendar(&mut self, deleted: &DeletedCalendar) -> Result<()> {
        self.write(|changes| {
            save_calendar(changes, &deleted.calendar)?;
            for event in &deleted.events {
                events::save_event(changes, event)?;
            }
            Ok(())
        })
    }

    pub fn lists(&self) -> Result<Vec<TaskList>> {
        load_lists(&self.conn)
    }

    pub fn save_list(&mut self, list: &TaskList) -> Result<()> {
        self.write(|changes| save_list(changes, list))
    }

    /// Also deletes the list's tasks. Returns all of it, for
    /// [`restore_list`](Self::restore_list), or `None` if there is no such list.
    pub fn delete_list(&mut self, id: ListId) -> Result<Option<DeletedList>> {
        self.write(|changes| {
            let lists = load_lists(changes.conn)?;
            let Some(list) = lists.into_iter().find(|l| l.id == id) else {
                return Ok(None);
            };
            let tasks = tasks::load_tasks(changes.conn, "list_id = ?1", [id])?;
            for task in &tasks {
                tasks::delete_task(changes, task.id)?;
            }
            changes.forget(ItemKind::List, id.0)?;
            changes
                .conn
                .execute("DELETE FROM lists WHERE id = ?1", [id])?;
            Ok(Some(DeletedList { list, tasks }))
        })
    }

    /// Brings back a list and what was in it.
    pub fn restore_list(&mut self, deleted: &DeletedList) -> Result<()> {
        self.write(|changes| {
            save_list(changes, &deleted.list)?;
            for task in &deleted.tasks {
                tasks::save_task(changes, task)?;
            }
            Ok(())
        })
    }

    pub fn mail(&self, id: MailId) -> Result<Option<Mail>> {
        load_mail(&self.conn, id)
    }

    /// Adds the mail, or updates it if it is already stored. Its id must come
    /// from [`MailId::for_message`].
    pub fn save_mail(&mut self, mail: &Mail) -> Result<()> {
        if mail.id != MailId::for_message(&mail.message_id) {
            return Err(Error::Invalid("the mail's id doesn't match its message id"));
        }
        self.write(|changes| save_mail(changes, mail))
    }

    pub fn delete_mail(&mut self, id: MailId) -> Result<()> {
        self.write(|changes| {
            for mut task in tasks::load_tasks(changes.conn, "mail_id = ?1", [id])? {
                task.mail_id = None;
                tasks::save_task(changes, &task)?;
            }
            changes.forget(ItemKind::Mail, id.0)?;
            changes
                .conn
                .execute("DELETE FROM mail WHERE id = ?1", [id])?;
            Ok(())
        })
    }
}

fn load_settings(conn: &Connection) -> Result<Settings> {
    let json: Option<String> = conn
        .query_row("SELECT value FROM settings", [], |row| row.get(0))
        .optional()?;
    Ok(match json {
        Some(json) => serde_json::from_str(&json)?,
        None => Settings::default(),
    })
}

/// Only records what is different, so that the defaults of a new device don't
/// replace what the user chose on another one.
fn save_settings(changes: &Changes, before: &Settings, after: &Settings) -> Result<()> {
    let before = to_fields(before)?;
    for (name, value) in to_fields(after)? {
        if before.get(&name) != Some(&value) {
            changes.set(ItemKind::Settings, SETTINGS_ID, &name, &value)?;
        }
    }
    let fields = changes::load(changes.conn, ItemKind::Settings, SETTINGS_ID)?;
    write_settings(changes.conn, &fields)
}

fn write_settings(conn: &Connection, fields: &Fields) -> Result<()> {
    // Fails if the settings would be unreadable from now on.
    let json = serde_json::to_string(fields)?;
    serde_json::from_str::<Settings>(&json)?;
    conn.execute(
        "INSERT INTO settings (id, value) VALUES (1, ?1)
         ON CONFLICT (id) DO UPDATE SET value = excluded.value",
        [json],
    )?;
    Ok(())
}

fn load_calendars(conn: &Connection) -> Result<Vec<Calendar>> {
    let mut query =
        conn.prepare_cached("SELECT id, name, color, visible FROM calendars ORDER BY name, id")?;
    let rows = query.query_map([], |row| {
        Ok(Calendar {
            id: row.get(0)?,
            name: row.get(1)?,
            color: row.get(2)?,
            visible: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn save_calendar(changes: &Changes, calendar: &Calendar) -> Result<()> {
    write_calendar(changes.conn, calendar)?;
    changes.record(ItemKind::Calendar, calendar.id.0, &to_fields(calendar)?)
}

fn write_calendar(conn: &Connection, calendar: &Calendar) -> Result<()> {
    conn.execute(
        "INSERT INTO calendars (id, name, color, visible) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (id) DO UPDATE SET
            name = excluded.name, color = excluded.color, visible = excluded.visible",
        params![calendar.id, calendar.name, calendar.color, calendar.visible],
    )?;
    Ok(())
}

fn load_lists(conn: &Connection) -> Result<Vec<TaskList>> {
    let mut query = conn.prepare_cached("SELECT id, name FROM lists ORDER BY name, id")?;
    let rows = query.query_map([], |row| {
        Ok(TaskList {
            id: row.get(0)?,
            name: row.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn save_list(changes: &Changes, list: &TaskList) -> Result<()> {
    write_list(changes.conn, list)?;
    changes.record(ItemKind::List, list.id.0, &to_fields(list)?)
}

fn write_list(conn: &Connection, list: &TaskList) -> Result<()> {
    conn.execute(
        "INSERT INTO lists (id, name) VALUES (?1, ?2)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name",
        params![list.id, list.name],
    )?;
    Ok(())
}

fn load_mail(conn: &Connection, id: MailId) -> Result<Option<Mail>> {
    conn.query_row("SELECT * FROM mail WHERE id = ?1", [id], |row| {
        Ok(mail_from_row(row))
    })
    .optional()?
    .transpose()
}

fn save_mail(changes: &Changes, mail: &Mail) -> Result<()> {
    write_mail(changes.conn, mail)?;
    // As stored, in whole seconds.
    if let Some(stored) = load_mail(changes.conn, mail.id)? {
        changes.record(ItemKind::Mail, mail.id.0, &to_fields(&stored)?)?;
    }
    Ok(())
}

fn write_mail(conn: &Connection, mail: &Mail) -> Result<()> {
    conn.execute(
        "INSERT INTO mail
            (id, message_id, from_name, from_address, subject, body, received_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (id) DO UPDATE SET
            message_id = excluded.message_id, from_name = excluded.from_name,
            from_address = excluded.from_address, subject = excluded.subject,
            body = excluded.body, received_at = excluded.received_at",
        params![
            mail.id,
            mail.message_id,
            mail.from_name,
            mail.from_address,
            mail.subject,
            mail.body,
            seconds(mail.received_at),
        ],
    )?;
    let body = [&*mail.from_name, &*mail.from_address, &*mail.body].join("\n");
    search::index(conn, ItemId::Mail(mail.id), &mail.subject, &body)
}

/// Records what was stored before there was a record of changes.
fn record_everything(changes: &Changes) -> Result<()> {
    let conn = changes.conn;
    save_settings(changes, &Settings::default(), &load_settings(conn)?)?;
    for calendar in load_calendars(conn)? {
        save_calendar(changes, &calendar)?;
    }
    for list in load_lists(conn)? {
        save_list(changes, &list)?;
    }
    let mut mail = conn.prepare("SELECT * FROM mail")?;
    for mail in mail.query_and_then([], mail_from_row)? {
        save_mail(changes, &mail?)?;
    }
    for event in events::load_events(conn, "true", [])? {
        if event.replaces.is_some() {
            // These used to have random ids. Make room for the right one.
            conn.execute("DELETE FROM events WHERE id = ?1", [event.id])?;
        }
        events::save_event(changes, &event)?;
    }
    for task in tasks::load_tasks(conn, "true", [])? {
        tasks::save_task(changes, &task)?;
    }
    Ok(())
}

fn mail_from_row(row: &Row) -> Result<Mail> {
    Ok(Mail {
        id: row.get("id")?,
        message_id: row.get("message_id")?,
        from_name: row.get("from_name")?,
        from_address: row.get("from_address")?,
        subject: row.get("subject")?,
        body: row.get("body")?,
        received_at: timestamp(row.get("received_at")?)?,
    })
}

fn migrate(conn: &mut Connection, migrations: &[&str]) -> Result<()> {
    // Taking the write lock first keeps two processes from both upgrading.
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let found: u32 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let supported = migrations.len() as u32;
    if found > supported {
        return Err(Error::NewerDatabase { found, supported });
    }
    for sql in &migrations[found as usize..] {
        tx.execute_batch(sql)?;
    }
    tx.pragma_update(None, "user_version", supported)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_run_once_and_in_order() {
        let mut conn = Connection::open_in_memory().unwrap();
        let first = "CREATE TABLE a (x)";
        migrate(&mut conn, &[first]).unwrap();
        migrate(&mut conn, &[first]).unwrap();
        migrate(&mut conn, &[first, "ALTER TABLE a ADD COLUMN y"]).unwrap();
        conn.execute("INSERT INTO a (x, y) VALUES (1, 2)", [])
            .unwrap();
    }

    #[test]
    fn failed_migration_changes_nothing() {
        let mut conn = Connection::open_in_memory().unwrap();
        assert!(migrate(&mut conn, &["CREATE TABLE a (x)", "not sql"]).is_err());
        migrate(&mut conn, &["CREATE TABLE a (x)"]).unwrap();
    }

    #[test]
    fn refuses_a_newer_database() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(
            migrate(&mut conn, MIGRATIONS),
            Err(Error::NewerDatabase { found: 99, .. })
        ));
    }

    #[test]
    fn records_what_an_older_version_stored() {
        let mut old = Connection::open_in_memory().unwrap();
        migrate(&mut old, &MIGRATIONS[..1]).unwrap();
        let id = |n: u32| format!("00000000-0000-7000-8000-{n:012}");
        let [list, task, step, calendar, series, moved] = [1, 2, 3, 4, 5, 6].map(id);
        old.execute_batch(&format!(
            "INSERT INTO settings VALUES (1, '{{\"task_minutes\": 45}}');
             INSERT INTO lists VALUES ('{list}', 'Home');
             INSERT INTO tasks VALUES ('{task}', '{list}', 'Gym', '', NULL, NULL, NULL, NULL,
                '[]', '[]', NULL, 0, NULL);
             INSERT INTO steps VALUES ('{step}', '{task}', 0, 'Pack', 1);
             INSERT INTO calendars VALUES ('{calendar}', 'Personal', '#000000', 1);
             INSERT INTO events VALUES ('{series}', '{calendar}', 'Class', '', '',
                '2026-12-28T09:00:00', 'Europe/Budapest', 60, 0, 0, 'FREQ=DAILY',
                '[\"2026-12-30T09:00:00\"]', '[]', NULL, NULL);
             INSERT INTO events VALUES ('{moved}', '{calendar}', 'Class', '', '',
                '2026-12-29T14:00:00', 'Europe/Budapest', 60, 0, 0, NULL, '[]', '[]',
                '{series}', '2026-12-29T09:00:00');"
        ))
        .unwrap();
        let old = Store::prepare(old, || Timestamp::UNIX_EPOCH).unwrap();

        let mut new = Store::open_in_memory(|| Timestamp::UNIX_EPOCH).unwrap();
        let delta = old.changes_since(&new.seen().unwrap()).unwrap();
        new.merge(&delta).unwrap();
        for store in [&old, &new] {
            assert_eq!(store.settings().unwrap().task_minutes, 45);
            assert!(store.open_tasks().unwrap()[0].steps[0].done);
            let events = events::load_events(&store.conn, "true ORDER BY title, zone", []).unwrap();
            assert_eq!(events.len(), 2);
            let moved = events.iter().find(|e| e.replaces.is_some()).unwrap();
            let replaces = moved.replaces.as_ref().unwrap();
            assert_eq!(moved.id, crate::EventId::for_occurrence(replaces));
            let series = store.event(replaces.series).unwrap().unwrap();
            assert_eq!(series.repeat.unwrap().except.len(), 1);
        }
    }
}
