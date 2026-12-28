use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};

use super::Store;
use crate::{EventTime, Interval, Reminder, Result, model::ItemId};

/// Reminders further ahead of their item than this are never shown. Without a
/// limit, one absurd value would mean expanding repeats for thousands of years.
const LONGEST_MINUTES: u32 = 366 * 24 * 60;

/// A reminder at the exact time it should be shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DueReminder {
    pub at: Timestamp,
    pub item: ItemId,
    pub title: String,
    /// Empty for tasks.
    pub location: String,
    /// When the item itself takes place.
    pub time: Interval,
    pub all_day: bool,
}

impl Store {
    /// The reminders to show from `range.start` up to but not including
    /// `range.end`, in order. Tasks that are done have none.
    pub fn reminders(&self, range: Interval, tz: &TimeZone) -> Result<Vec<DueReminder>> {
        // Items are stored in whole seconds, hence the extra one. The exact
        // check is below.
        let ahead = SignedDuration::from_mins(self.longest_reminder()?.into())
            + SignedDuration::from_secs(1);
        let items = Interval {
            start: range.start,
            end: range.end.checked_add(ahead).unwrap_or(Timestamp::MAX),
        };

        let mut due = Vec::new();
        for occurrence in self.occurrences(items, tz)? {
            let event = occurrence.event;
            let template = DueReminder {
                at: range.start,
                item: ItemId::Event(event.id),
                title: event.title,
                location: event.location,
                time: occurrence.time.interval(tz)?,
                all_day: matches!(occurrence.time, EventTime::AllDay { .. }),
            };
            add_due(&mut due, range, &event.reminders, &template);
        }
        let settings = self.settings()?;
        for task in self.planned_tasks(items, tz)? {
            if task.is_done() {
                continue;
            }
            let Some(time) = task.interval(&settings, tz)? else {
                continue;
            };
            let template = DueReminder {
                at: range.start,
                item: ItemId::Task(task.id),
                all_day: task.is_all_day(),
                title: task.title,
                location: String::new(),
                time,
            };
            add_due(&mut due, range, &task.reminders, &template);
        }
        due.sort_by_key(|reminder| reminder.at);
        Ok(due)
    }

    /// A reminder that was shown before, brought up to date. `None` if there is
    /// nothing to remind of any more: the item was deleted, done or moved.
    pub fn refresh_reminder(
        &self,
        reminder: &DueReminder,
        tz: &TimeZone,
    ) -> Result<Option<DueReminder>> {
        let start = reminder.time.start;
        Ok(match reminder.item {
            ItemId::Task(id) => {
                let Some(task) = self.task(id)?.filter(|task| !task.is_done()) else {
                    return Ok(None);
                };
                let time = task.interval(&self.settings()?, tz)?;
                time.filter(|time| time.start == start)
                    .map(|time| DueReminder {
                        title: task.title,
                        time,
                        ..reminder.clone()
                    })
            }
            ItemId::Event(id) => {
                let mut found = None;
                for occurrence in self.occurrences(reminder.time, tz)? {
                    let time = occurrence.time.interval(tz)?;
                    if occurrence.event.id == id && time.start == start {
                        found = Some(DueReminder {
                            title: occurrence.event.title,
                            location: occurrence.event.location,
                            time,
                            ..reminder.clone()
                        });
                    }
                }
                found
            }
            ItemId::Mail(_) => None,
        })
    }

    fn longest_reminder(&self) -> Result<u32> {
        Ok(self.conn.query_row(
            "SELECT coalesce(max(minutes), 0) FROM (
                SELECT value ->> 'minutes_before' AS minutes
                FROM events, json_each(events.reminders)
                UNION ALL
                SELECT value ->> 'minutes_before'
                FROM tasks, json_each(tasks.reminders)
                WHERE completed_at IS NULL
             ) WHERE minutes <= ?1",
            [LONGEST_MINUTES],
            |row| row.get(0),
        )?)
    }
}

fn add_due(
    due: &mut Vec<DueReminder>,
    range: Interval,
    reminders: &[Reminder],
    template: &DueReminder,
) {
    for reminder in reminders {
        let before = SignedDuration::from_mins(reminder.minutes_before.into());
        if let Ok(at) = template.time.start.checked_sub(before)
            && range.start <= at
            && at < range.end
        {
            due.push(DueReminder {
                at,
                ..template.clone()
            });
        }
    }
}
