use jiff::{Timestamp, ToSpan, civil::Time, tz::TimeZone};
use rusqlite::{Connection, Params, Row, params};

use super::{
    Store,
    changes::{Changes, ItemKind, step_to_fields, task_to_fields},
    search,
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
             ORDER BY coalesce(planned_at, unixepoch(planned_day)) NULLS FIRST, due NULLS LAST, created_at, id",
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
    /// `tz` decides which days are in it.
    pub fn planned_tasks(&self, range: Interval, tz: &TimeZone) -> Result<Vec<Task>> {
        let first_day = tz.to_datetime(range.start).date();
        // The day that starts right at the end is no longer part of it.
        let last = range.end.checked_sub(1.nanosecond())?;
        let last_day = tz.to_datetime(last.max(range.start)).date();
        let settings = self.settings()?;
        load_tasks(
            &self.conn,
            "(planned_at < ?2 AND planned_at + coalesce(minutes, ?3) * 60 > ?1)
                OR planned_day BETWEEN ?4 AND ?5
             ORDER BY coalesce(planned_at, unixepoch(planned_day)), id",
            params![
                seconds(range.start),
                seconds(range.end),
                settings.task_minutes,
                first_day.to_string(),
                last_day.to_string(),
            ],
        )
    }

    /// Adds the task, or replaces it if it is already stored. For an edit in
    /// an app, use [`update_task`](Self::update_task).
    pub fn save_task(&mut self, task: &Task) -> Result<()> {
        self.write(|changes| save_task(changes, task))
    }

    pub fn delete_task(&mut self, id: TaskId) -> Result<()> {
        self.write(|changes| delete_task(changes, id))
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
        self.write(|changes| {
            let mut task = load_task(changes.conn, id)?.ok_or(Error::TaskNotFound(id))?;
            if task.is_done() {
                return Ok(None);
            }
            // If it was done before and then made to repeat again, the usual
            // id is taken.
            let mut next_id = id.next();
            if load_task(changes.conn, next_id)?.is_some() {
                next_id = TaskId::new();
            }
            let next = next_task(&task, next_id, now, tz)?;
            task.completed_at = Some(now);
            // The next one carries the rule on. Keeping it here as well would
            // add another copy if this task is reopened and done again.
            if next.is_some() {
                task.repeat = None;
            }
            save_task(changes, &task)?;
            let Some(next) = next else {
                return Ok(None);
            };
            save_task(changes, &next)?;
            // As stored, so that `undo_complete` can tell whether it changed.
            load_task(changes.conn, next.id)
        })
    }

    /// Takes back [`complete_task`](Self::complete_task) for a repeating task.
    /// `before` is the task before that, and `next` is what it returned.
    ///
    /// The next task is deleted, and this one repeats again. If the next one
    /// was changed or done since, it stays and carries the rule on; then this
    /// only reopens the task. Returns whether the next one is gone.
    pub fn undo_complete(&mut self, before: &Task, next: &Task) -> Result<bool> {
        self.write(|changes| {
            let mut task = load_task(changes.conn, before.id)?.ok_or(Error::Deleted)?;
            let untouched = load_task(changes.conn, next.id)?.as_ref() == Some(next);
            // Not if it was reopened and edited to repeat in another way.
            let undone = untouched && task.is_done() && task.repeat.is_none();
            if undone {
                delete_task(changes, next.id)?;
                task.repeat.clone_from(&before.repeat);
            }
            task.completed_at = None;
            save_task(changes, &task)?;
            Ok(undone)
        })
    }

    pub fn reopen_task(&mut self, id: TaskId) -> Result<()> {
        self.write(|changes| {
            let mut task = load_task(changes.conn, id)?.ok_or(Error::TaskNotFound(id))?;
            task.completed_at = None;
            save_task(changes, &task)
        })
    }
}

pub(super) fn save_task(changes: &Changes, task: &Task) -> Result<()> {
    let conn = changes.conn;
    write_task(conn, task)?;
    for id in step_ids(conn, task.id)? {
        if !task.steps.iter().any(|step| step.id == id) {
            changes.forget(ItemKind::Step, id.0)?;
        }
    }
    conn.execute("DELETE FROM steps WHERE task_id = ?1", [task.id])?;
    for (position, step) in task.steps.iter().enumerate() {
        write_step(conn, task.id, position, step)?;
        let fields = step_to_fields(task.id, position, step)?;
        changes.record(ItemKind::Step, step.id.0, &fields)?;
    }
    index_task(conn, task.id)?;
    // Times are stored in whole seconds, and a day not next to a time. Reading
    // the task back keeps the rest from looking like a change the next time.
    if let Some(stored) = load_task(conn, task.id)? {
        changes.record(ItemKind::Task, task.id.0, &task_to_fields(&stored)?)?;
    }
    Ok(())
}

pub(super) fn delete_task(changes: &Changes, id: TaskId) -> Result<()> {
    for step in step_ids(changes.conn, id)? {
        changes.forget(ItemKind::Step, step.0)?;
    }
    changes.forget(ItemKind::Task, id.0)?;
    changes
        .conn
        .execute("DELETE FROM tasks WHERE id = ?1", [id])?;
    Ok(())
}

fn step_ids(conn: &Connection, task: TaskId) -> Result<Vec<StepId>> {
    let mut query = conn.prepare_cached("SELECT id FROM steps WHERE task_id = ?1")?;
    let ids = query.query_map([task], |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

fn next_task(task: &Task, id: TaskId, now: Timestamp, tz: &TimeZone) -> Result<Option<Task>> {
    let Some(repeat) = &task.repeat else {
        return Ok(None);
    };
    let today = tz.to_datetime(now).date();
    let (current, after) = match (task.planned_at, task.planned_day.or(task.due)) {
        (Some(planned), _) => (tz.to_datetime(planned), tz.to_datetime(now)),
        // Without a time, one for today is not in the past yet.
        (None, Some(day)) => (
            day.to_datetime(Time::midnight()),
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
    next.id = id;
    next.created_at = now;
    next.repeat = Some(repeat);
    for step in &mut next.steps {
        step.id = step.id.copied_to(id);
        step.done = false;
    }
    if task.planned_at.is_some() || task.is_all_day() {
        if task.is_all_day() {
            next.planned_day = Some(start.date());
        } else {
            next.planned_at = Some(start.to_zoned_datetime(tz.clone())?.timestamp());
        }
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

pub(super) fn load_task(conn: &Connection, id: TaskId) -> Result<Option<Task>> {
    Ok(load_tasks(conn, "id = ?1", [id])?.pop())
}

pub(super) fn load_tasks(
    conn: &Connection,
    filter: &str,
    params: impl Params,
) -> Result<Vec<Task>> {
    let mut query = conn.prepare_cached(&format!("SELECT * FROM tasks WHERE {filter}"))?;
    let mut tasks = query
        .query_and_then(params, task_from_row)?
        .collect::<Result<Vec<_>>>()?;
    let mut steps = conn.prepare_cached(
        "SELECT id, title, done FROM steps WHERE task_id = ?1 ORDER BY position, id",
    )?;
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
    let planned_day: Option<String> = row.get("planned_day")?;
    let completed_at: Option<i64> = row.get("completed_at")?;
    Ok(Task {
        id: row.get("id")?,
        list_id: row.get("list_id")?,
        title: row.get("title")?,
        notes: row.get("notes")?,
        due: due.map(|due| due.parse()).transpose()?,
        planned_at: planned_at.map(timestamp).transpose()?,
        planned_day: planned_day.map(|day| day.parse()).transpose()?,
        minutes: row.get("minutes")?,
        steps: Vec::new(),
        repeat: repeat_from_row(row)?,
        reminders: serde_json::from_str(&row.get::<_, String>("reminders")?)?,
        mail_id: row.get("mail_id")?,
        created_at: timestamp(row.get("created_at")?)?,
        completed_at: completed_at.map(timestamp).transpose()?,
    })
}

/// Only the row itself, without the steps. Use [`save_task`] for changes made
/// on this device.
pub(super) fn write_task(conn: &Connection, task: &Task) -> Result<()> {
    let (rule, except) = repeat_to_columns(task.repeat.as_ref())?;
    // Two devices can set one each. The exact time says more.
    let planned_day = task.planned_day.filter(|_| task.planned_at.is_none());
    conn.execute(
        "INSERT INTO tasks
            (id, list_id, title, notes, due, planned_at, minutes, repeat_rule, repeat_except,
             reminders, mail_id, created_at, completed_at, planned_day)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
         ON CONFLICT (id) DO UPDATE SET
            list_id = excluded.list_id, title = excluded.title, notes = excluded.notes,
            due = excluded.due, planned_at = excluded.planned_at, minutes = excluded.minutes,
            repeat_rule = excluded.repeat_rule, repeat_except = excluded.repeat_except,
            reminders = excluded.reminders, mail_id = excluded.mail_id,
            created_at = excluded.created_at, completed_at = excluded.completed_at,
            planned_day = excluded.planned_day",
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
            planned_day.map(|day| day.to_string()),
        ],
    )?;
    Ok(())
}

pub(super) fn write_step(
    conn: &Connection,
    task: TaskId,
    position: usize,
    step: &Step,
) -> Result<()> {
    let written = conn
        .prepare_cached(
            "INSERT INTO steps (id, task_id, position, title, done) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (id) DO UPDATE SET
            position = excluded.position, title = excluded.title, done = excluded.done
         WHERE task_id = excluded.task_id",
        )?
        .execute(params![
            step.id,
            task,
            position as i64,
            step.title,
            step.done
        ])?;
    if written == 0 {
        return Err(Error::Invalid("a step can't be in two tasks"));
    }
    Ok(())
}

/// Makes the task findable as it is stored now.
pub(super) fn index_task(conn: &Connection, id: TaskId) -> Result<()> {
    let Some(task) = load_task(conn, id)? else {
        return Ok(());
    };
    let mut body = task.notes;
    for step in &task.steps {
        body.push('\n');
        body.push_str(&step.title);
    }
    search::index(conn, ItemId::Task(id), &task.title, &body)
}
