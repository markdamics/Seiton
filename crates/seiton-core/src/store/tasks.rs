use jiff::{Timestamp, ToSpan, civil::Time, tz::TimeZone};
use rusqlite::{Connection, Params, Row, params};

use super::{
    Store, search,
    sql::{repeat_from_row, repeat_to_columns, seconds, timestamp},
};
use crate::{Error, Interval, Result, Step, StepId, Task, TaskId, model::ItemId};

impl Store {
    pub fn task(&self, id: TaskId) -> Result<Option<Task>> {
        load_task(&self.conn, id)
    }

    /// Every task that isn't done: first those that need a time, by due date,
    /// then the planned ones in order.
    pub fn open_tasks(&self) -> Result<Vec<Task>> {
        load_tasks(
            &self.conn,
            "completed_at IS NULL
             ORDER BY planned_at NULLS FIRST, due NULLS LAST, created_at, id",
            [],
        )
    }

    /// Tasks marked done at or after `since`, latest first.
    pub fn done_tasks(&self, since: Timestamp) -> Result<Vec<Task>> {
        load_tasks(
            &self.conn,
            "completed_at >= ?1 ORDER BY completed_at DESC, id",
            [seconds(since)],
        )
    }

    /// Tasks planned for some part of `range`, done or not, in order.
    pub fn planned_tasks(&self, range: Interval) -> Result<Vec<Task>> {
        let settings = self.settings()?;
        load_tasks(
            &self.conn,
            "planned_at < ?2 AND planned_at + coalesce(minutes, ?3) * 60 > ?1
             ORDER BY planned_at, id",
            params![
                seconds(range.start),
                seconds(range.end),
                settings.task_minutes
            ],
        )
    }

    /// Adds the task, or updates it if it is already stored.
    pub fn save_task(&mut self, task: &Task) -> Result<()> {
        let tx = self.conn.transaction()?;
        write_task(&tx, task)?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_task(&mut self, id: TaskId) -> Result<()> {
        self.conn.execute("DELETE FROM tasks WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Marks a task done. If it repeats, this also adds and returns the next
    /// one, skipping any that would already be in the past.
    ///
    /// Does nothing if the task was done before.
    pub fn complete_task(
        &mut self,
        id: TaskId,
        now: Timestamp,
        tz: &TimeZone,
    ) -> Result<Option<Task>> {
        let tx = self.conn.transaction()?;
        let mut task = load_task(&tx, id)?.ok_or(Error::TaskNotFound(id))?;
        if task.is_done() {
            return Ok(None);
        }
        let next = next_task(&task, now, tz)?;
        task.completed_at = Some(now);
        // The next one carries the rule on. Keeping it here as well would add
        // another copy if this task is reopened and done again.
        if next.is_some() {
            task.repeat = None;
        }
        write_task(&tx, &task)?;
        if let Some(next) = &next {
            write_task(&tx, next)?;
        }
        tx.commit()?;
        Ok(next)
    }

    pub fn reopen_task(&mut self, id: TaskId) -> Result<()> {
        let changed = self
            .conn
            .execute("UPDATE tasks SET completed_at = NULL WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(Error::TaskNotFound(id));
        }
        Ok(())
    }
}

fn next_task(task: &Task, now: Timestamp, tz: &TimeZone) -> Result<Option<Task>> {
    let Some(repeat) = &task.repeat else {
        return Ok(None);
    };
    let today = tz.to_datetime(now).date();
    let (current, after) = match (task.planned_at, task.due) {
        (Some(planned), _) => (tz.to_datetime(planned), tz.to_datetime(now)),
        // Without a time, one due today is not in the past yet.
        (None, Some(due)) => (
            due.to_datetime(Time::midnight()),
            today.yesterday()?.to_datetime(Time::midnight()),
        ),
        (None, None) => {
            let today = today.to_datetime(Time::midnight());
            (today, today)
        }
    };
    let Some((start, repeat)) = repeat.advance(current, after, tz)? else {
        return Ok(None);
    };

    let mut next = task.clone();
    next.id = TaskId::new();
    next.created_at = now;
    next.repeat = Some(repeat);
    for step in &mut next.steps {
        step.id = StepId::new();
        step.done = false;
    }
    if task.planned_at.is_some() {
        next.planned_at = Some(start.to_zoned_datetime(tz.clone())?.timestamp());
        // Keep the due date as far from the planned day as it was.
        let days = current.date().until(start.date())?.get_days();
        next.due = task
            .due
            .map(|due| due.checked_add(days.days()))
            .transpose()?;
    } else {
        next.due = Some(start.date());
    }
    Ok(Some(next))
}

fn load_task(conn: &Connection, id: TaskId) -> Result<Option<Task>> {
    Ok(load_tasks(conn, "id = ?1", [id])?.pop())
}

fn load_tasks(conn: &Connection, filter: &str, params: impl Params) -> Result<Vec<Task>> {
    let mut query = conn.prepare_cached(&format!("SELECT * FROM tasks WHERE {filter}"))?;
    let mut tasks = query
        .query_and_then(params, task_from_row)?
        .collect::<Result<Vec<_>>>()?;
    let mut steps = conn
        .prepare_cached("SELECT id, title, done FROM steps WHERE task_id = ?1 ORDER BY position")?;
    for task in &mut tasks {
        let rows = steps.query_map([task.id], |row| {
            Ok(Step {
                id: row.get(0)?,
                title: row.get(1)?,
                done: row.get(2)?,
            })
        })?;
        task.steps = rows.collect::<Result<_, _>>()?;
    }
    Ok(tasks)
}

/// Leaves `steps` empty: they are in a table of their own.
fn task_from_row(row: &Row) -> Result<Task> {
    let due: Option<String> = row.get("due")?;
    let planned_at: Option<i64> = row.get("planned_at")?;
    let completed_at: Option<i64> = row.get("completed_at")?;
    Ok(Task {
        id: row.get("id")?,
        list_id: row.get("list_id")?,
        title: row.get("title")?,
        notes: row.get("notes")?,
        due: due.map(|due| due.parse()).transpose()?,
        planned_at: planned_at.map(timestamp).transpose()?,
        minutes: row.get("minutes")?,
        steps: Vec::new(),
        repeat: repeat_from_row(row)?,
        reminders: serde_json::from_str(&row.get::<_, String>("reminders")?)?,
        mail_id: row.get("mail_id")?,
        created_at: timestamp(row.get("created_at")?)?,
        completed_at: completed_at.map(timestamp).transpose()?,
    })
}

fn write_task(conn: &Connection, task: &Task) -> Result<()> {
    let (rule, except) = repeat_to_columns(task.repeat.as_ref())?;
    conn.execute(
        "INSERT INTO tasks
            (id, list_id, title, notes, due, planned_at, minutes, repeat_rule, repeat_except,
             reminders, mail_id, created_at, completed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT (id) DO UPDATE SET
            list_id = excluded.list_id, title = excluded.title, notes = excluded.notes,
            due = excluded.due, planned_at = excluded.planned_at, minutes = excluded.minutes,
            repeat_rule = excluded.repeat_rule, repeat_except = excluded.repeat_except,
            reminders = excluded.reminders, mail_id = excluded.mail_id,
            created_at = excluded.created_at, completed_at = excluded.completed_at",
        params![
            task.id,
            task.list_id,
            task.title,
            task.notes,
            task.due.map(|due| due.to_string()),
            task.planned_at.map(seconds),
            task.minutes,
            rule,
            except,
            serde_json::to_string(&task.reminders)?,
            task.mail_id,
            seconds(task.created_at),
            task.completed_at.map(seconds),
        ],
    )?;
    conn.execute("DELETE FROM steps WHERE task_id = ?1", [task.id])?;
    let mut insert = conn.prepare_cached(
        "INSERT INTO steps (id, task_id, position, title, done) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for (position, step) in task.steps.iter().enumerate() {
        insert.execute(params![
            step.id,
            task.id,
            position as i64,
            step.title,
            step.done
        ])?;
    }
    let mut body = task.notes.clone();
    for step in &task.steps {
        body.push('\n');
        body.push_str(&step.title);
    }
    search::index(conn, ItemId::Task(task.id), &task.title, &body)
}
