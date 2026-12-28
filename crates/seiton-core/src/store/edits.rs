//! Edits made in an app, where the item may have changed since it was opened.
//!
//! An app passes the item both as it was and as the user left it. Only what is
//! different between the two is applied to what is stored now.

use std::collections::HashMap;

use uuid::Uuid;

use super::{
    Store,
    changes::{
        EXCEPT, Fields, event_from_fields, event_to_fields, from_fields, task_from_fields,
        task_to_fields, to_fields,
    },
    events::{load_events, save_event},
    load_calendars, load_settings, save_calendar, save_settings,
    tasks::{load_task, save_task},
};
use crate::{Calendar, Error, Event, Result, Settings, Step, StepId, Task};

const OTHER_ITEM: Error = Error::Invalid("an edit can't turn an item into another one");

impl Store {
    /// Applies an edit and returns the task as it is stored now. Fails if the
    /// task was deleted in the meantime; saving it would bring it back.
    pub fn update_task(&mut self, before: &Task, after: &Task) -> Result<Task> {
        if before.id != after.id {
            return Err(OTHER_ITEM);
        }
        self.write(|changes| {
            let stored = load_task(changes.conn, after.id)?.ok_or(Error::Deleted)?;
            let fields = edited(
                task_to_fields(&stored)?,
                &task_to_fields(before)?,
                task_to_fields(after)?,
            );
            let mut task = task_from_fields(after.id.0, fields)?;
            task.steps = edited_steps(&stored.steps, &before.steps, &after.steps);
            save_task(changes, &task)?;
            load_task(changes.conn, task.id)?.ok_or(Error::Deleted)
        })
    }

    /// Like [`update_task`](Self::update_task). To change one occurrence of a
    /// repeating event, use [`save_event`](Self::save_event) instead.
    pub fn update_event(&mut self, before: &Event, after: &Event) -> Result<Event> {
        if before.id != after.id || before.replaces != after.replaces {
            return Err(OTHER_ITEM);
        }
        self.write(|changes| {
            let stored = load_events(changes.conn, "id = ?1", [after.id])?;
            let stored = stored.first().ok_or(Error::Deleted)?;
            let fields = edited(
                event_to_fields(stored)?,
                &event_to_fields(before)?,
                event_to_fields(after)?,
            );
            let event = event_from_fields(after.id.0, fields)?;
            save_event(changes, &event)?;
            Ok(event)
        })
    }

    /// Like [`update_task`](Self::update_task).
    pub fn update_calendar(&mut self, before: &Calendar, after: &Calendar) -> Result<Calendar> {
        if before.id != after.id {
            return Err(OTHER_ITEM);
        }
        self.write(|changes| {
            let stored = load_calendars(changes.conn)?;
            let stored = stored.iter().find(|c| c.id == after.id);
            let fields = edited(
                to_fields(stored.ok_or(Error::Deleted)?)?,
                &to_fields(before)?,
                to_fields(after)?,
            );
            let calendar = from_fields(after.id.0, fields)?;
            save_calendar(changes, &calendar)?;
            Ok(calendar)
        })
    }

    /// Like [`update_task`](Self::update_task).
    pub fn update_settings(&mut self, before: &Settings, after: &Settings) -> Result<Settings> {
        self.write(|changes| {
            let stored = load_settings(changes.conn)?;
            let fields = edited(to_fields(&stored)?, &to_fields(before)?, to_fields(after)?);
            let settings = from_fields(Uuid::nil(), fields)?;
            save_settings(changes, &stored, &settings)?;
            Ok(settings)
        })
    }
}

fn edited(mut stored: Fields, before: &Fields, after: Fields) -> Fields {
    // Each cancelled occurrence has a field, which is gone when it is put back.
    for name in before.keys() {
        if name.starts_with(EXCEPT) && !after.contains_key(name) {
            stored.remove(name);
        }
    }
    for (name, value) in after {
        if before.get(&name) != Some(&value) {
            stored.insert(name, value);
        }
    }
    stored
}

fn edited_steps(stored: &[Step], before: &[Step], after: &[Step]) -> Vec<Step> {
    let by_id = |steps: &[Step]| -> HashMap<StepId, Step> {
        steps.iter().map(|step| (step.id, step.clone())).collect()
    };
    let (stored_by_id, before_by_id, after_by_id) = (by_id(stored), by_id(before), by_id(after));

    let merge = |id: &StepId| -> Option<Step> {
        match (
            stored_by_id.get(id),
            before_by_id.get(id),
            after_by_id.get(id),
        ) {
            // Added elsewhere, or by this edit.
            (Some(step), None, None) | (None, None, Some(step)) => Some(step.clone()),
            (Some(stored), Some(before), Some(after)) => {
                let mut step = stored.clone();
                if before.title != after.title {
                    step.title.clone_from(&after.title);
                }
                if before.done != after.done {
                    step.done = after.done;
                }
                Some(step)
            }
            // An edit that was sent twice.
            (Some(_), None, Some(after)) => Some(after.clone()),
            // Removed by this edit, or elsewhere.
            (_, Some(_), _) | (None, None, None) => None,
        }
    };

    // Keep the stored order, unless the edit is what changed it.
    let common = |steps: &[Step], other: &HashMap<StepId, Step>| -> Vec<StepId> {
        let ids = steps.iter().map(|step| step.id);
        ids.filter(|id| other.contains_key(id)).collect()
    };
    let reordered = common(before, &after_by_id) != common(after, &before_by_id);
    let (order, others) = if reordered {
        (after, stored)
    } else {
        (stored, after)
    };
    let mut ids: Vec<StepId> = order.iter().map(|step| step.id).collect();
    // Put the rest after the step that they followed.
    let mut place = 0;
    for step in others {
        if let Some(at) = ids.iter().position(|id| *id == step.id) {
            place = at + 1;
        } else {
            ids.insert(place, step.id);
            place += 1;
        }
    }
    ids.iter().filter_map(merge).collect()
}
