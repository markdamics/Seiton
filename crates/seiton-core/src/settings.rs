use jiff::civil::{Time, Weekday, time};
use serde::{Deserialize, Serialize};

/// Settings that change what the core computes. Settings that only change how
/// an app looks belong to that app.
///
/// Fields missing from stored settings get their default, so adding one needs
/// no migration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub day_start: Time,
    /// An end at or before the start means the day runs past midnight.
    pub day_end: Time,
    /// Used when a task has no length of its own.
    pub task_minutes: u32,
    /// Used when quick add makes an event with no length.
    pub event_minutes: u32,
    pub event_reminder_minutes: u32,
    pub remind_at_task_start: bool,
    pub week_start: WeekStart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WeekStart {
    Monday,
    Sunday,
}

impl From<WeekStart> for Weekday {
    fn from(start: WeekStart) -> Self {
        match start {
            WeekStart::Monday => Weekday::Monday,
            WeekStart::Sunday => Weekday::Sunday,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            day_start: time(8, 0, 0, 0),
            day_end: time(20, 0, 0, 0),
            task_minutes: 30,
            event_minutes: 60,
            event_reminder_minutes: 10,
            remind_at_task_start: true,
            week_start: WeekStart::Monday,
        }
    }
}
