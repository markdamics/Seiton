//! The local database. Each device has its own.

mod events;
mod plan;
mod reminders;
mod search;
mod sql;
mod tasks;

use std::{path::Path, time::Duration};

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};

use crate::{
    Calendar, CalendarId, Error, ListId, Mail, MailId, Result, Settings, TaskList, model::ItemId,
};
use sql::{seconds, timestamp};

pub use reminders::DueReminder;
pub use search::{SearchHit, SearchKind};

/// Each entry moves the database up one version. Never change one that has
/// been released: add another.
const MIGRATIONS: &[&str] = &[include_str!("001_initial.sql")];

pub struct Store {
    conn: Connection,
}

impl Store {
    /// Opens the database at `path`, creating or upgrading it if needed. The
    /// folder must exist.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path)?;
        // Lets the CLI read while seitond writes.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::prepare(conn)
    }

    /// A database that is gone when dropped, for tests and previews.
    pub fn open_in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut conn: Connection) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut conn, MIGRATIONS)?;
        Ok(Self { conn })
    }

    pub fn settings(&self) -> Result<Settings> {
        let json: Option<String> = self
            .conn
            .query_row("SELECT value FROM settings", [], |row| row.get(0))
            .optional()?;
        Ok(match json {
            Some(json) => serde_json::from_str(&json)?,
            None => Settings::default(),
        })
    }

    pub fn save_settings(&mut self, settings: &Settings) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (id, value) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET value = excluded.value",
            [serde_json::to_string(settings)?],
        )?;
        Ok(())
    }

    pub fn calendars(&self) -> Result<Vec<Calendar>> {
        let mut query = self
            .conn
            .prepare_cached("SELECT id, name, color, visible FROM calendars ORDER BY name, id")?;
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

    pub fn save_calendar(&mut self, calendar: &Calendar) -> Result<()> {
        self.conn.execute(
            "INSERT INTO calendars (id, name, color, visible) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET
                name = excluded.name, color = excluded.color, visible = excluded.visible",
            params![calendar.id, calendar.name, calendar.color, calendar.visible],
        )?;
        Ok(())
    }

    /// Also deletes the calendar's events.
    pub fn delete_calendar(&mut self, id: CalendarId) -> Result<()> {
        self.conn
            .execute("DELETE FROM calendars WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn lists(&self) -> Result<Vec<TaskList>> {
        let mut query = self
            .conn
            .prepare_cached("SELECT id, name FROM lists ORDER BY name, id")?;
        let rows = query.query_map([], |row| {
            Ok(TaskList {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn save_list(&mut self, list: &TaskList) -> Result<()> {
        self.conn.execute(
            "INSERT INTO lists (id, name) VALUES (?1, ?2)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name",
            params![list.id, list.name],
        )?;
        Ok(())
    }

    /// Also deletes the list's tasks.
    pub fn delete_list(&mut self, id: ListId) -> Result<()> {
        self.conn.execute("DELETE FROM lists WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn mail(&self, id: MailId) -> Result<Option<Mail>> {
        self.conn
            .query_row("SELECT * FROM mail WHERE id = ?1", [id], |row| {
                Ok(mail_from_row(row))
            })
            .optional()?
            .transpose()
    }

    pub fn save_mail(&mut self, mail: &Mail) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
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
        search::index(&tx, ItemId::Mail(mail.id), &mail.subject, &body)?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_mail(&mut self, id: MailId) -> Result<()> {
        self.conn.execute("DELETE FROM mail WHERE id = ?1", [id])?;
        Ok(())
    }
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
}
