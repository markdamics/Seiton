use std::{fmt, str::FromStr};

use jiff::{
    SignedDuration, Timestamp, ToSpan, ZonedDateTime,
    civil::{Date, DateTime},
    tz::TimeZone,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Interval, Recurrence, Result, Settings};

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            #[allow(clippy::new_without_default)] // A default id should not be a random one.
            pub fn new() -> Self {
                Self(Uuid::now_v7())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                s.parse().map(Self)
            }
        }
    )*};
}

ids!(
    CalendarId, ListId, TaskId, StepId, EventId, MailId, DeviceId
);

// Two devices can do the same thing before they are synced. Where that makes a
// new item, its id must come out the same, or the user would get it twice.

impl TaskId {
    /// The task that follows this one when it repeats.
    pub(crate) fn next(self) -> Self {
        Self(Uuid::new_v5(&self.0, b"next"))
    }
}

impl StepId {
    /// The copy of this step in another task.
    pub(crate) fn copied_to(self, task: TaskId) -> Self {
        Self(Uuid::new_v5(&task.0, self.0.as_bytes()))
    }
}

impl EventId {
    /// The id of an event that stands in for one occurrence of another.
    pub fn for_occurrence(replaces: &Replaces) -> Self {
        let start = replaces.original_start.to_string();
        Self(Uuid::new_v5(&replaces.series.0, start.as_bytes()))
    }
}

impl MailId {
    /// The id of the mail with this `Message-ID`.
    pub fn for_message(message_id: &str) -> Self {
        let url = format!("mid:{message_id}");
        Self(Uuid::new_v5(&Uuid::NAMESPACE_URL, url.as_bytes()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Calendar {
    pub id: CalendarId,
    pub name: String,
    /// As `#rrggbb`. Apps may adjust it to fit the theme.
    pub color: String,
    /// Hidden calendars are not drawn, but their events still count as busy.
    pub visible: bool,
}

impl Calendar {
    pub fn new(name: impl Into<String>, color: impl Into<String>) -> Self {
        Self {
            id: CalendarId::new(),
            name: name.into(),
            color: color.into(),
            visible: true,
        }
    }
}

/// A list that tasks belong to, such as "Home".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskList {
    pub id: ListId,
    pub name: String,
}

impl TaskList {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: ListId::new(),
            name: name.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub list_id: ListId,
    pub title: String,
    pub notes: String,
    /// The last day to finish it.
    pub due: Option<Date>,
    /// When the user plans to work on it. If `planned_day` is `None` as well, it
    /// still needs a time.
    pub planned_at: Option<Timestamp>,
    /// The day to work on it at any time, wherever the user is. An exact time
    /// in `planned_at` wins: the store then drops this.
    pub planned_day: Option<Date>,
    /// `None` means the usual task length from the settings.
    pub minutes: Option<u32>,
    pub steps: Vec<Step>,
    /// Counted from the planned time, or else the due date.
    pub repeat: Option<Recurrence>,
    pub reminders: Vec<Reminder>,
    /// The mail this task was made from.
    pub mail_id: Option<MailId>,
    pub created_at: Timestamp,
    pub completed_at: Option<Timestamp>,
}

impl Task {
    pub fn new(list_id: ListId, title: impl Into<String>, created_at: Timestamp) -> Self {
        Self {
            id: TaskId::new(),
            list_id,
            title: title.into(),
            notes: String::new(),
            due: None,
            planned_at: None,
            planned_day: None,
            minutes: None,
            steps: Vec::new(),
            repeat: None,
            reminders: Vec::new(),
            mail_id: None,
            created_at,
            completed_at: None,
        }
    }

    pub fn is_done(&self) -> bool {
        self.completed_at.is_some()
    }

    pub fn length(&self, settings: &Settings) -> u32 {
        self.minutes.unwrap_or(settings.task_minutes)
    }

    /// Whether it is planned for a whole day instead of an exact time.
    pub fn is_all_day(&self) -> bool {
        self.planned_at.is_none() && self.planned_day.is_some()
    }

    /// The time this task is planned for, if it has been planned. `tz` is where
    /// the user is, which decides when a whole day begins and ends.
    pub fn interval(&self, settings: &Settings, tz: &TimeZone) -> Result<Option<Interval>> {
        if let Some(start) = self.planned_at {
            return Ok(Some(Interval::from_minutes(start, self.length(settings))));
        }
        let day = self.planned_day;
        day.map(|start| EventTime::AllDay { start, days: 1 }.interval(tz))
            .transpose()
    }
}

/// One part of a task, such as "Outline".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub id: StepId,
    pub title: String,
    pub done: bool,
}

impl Step {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: StepId::new(),
            title: title.into(),
            done: false,
        }
    }
}

/// A notification before an event starts, or before a task's planned time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Reminder {
    pub minutes_before: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub id: EventId,
    pub calendar_id: CalendarId,
    pub title: String,
    pub notes: String,
    pub location: String,
    pub time: EventTime,
    pub repeat: Option<Recurrence>,
    pub reminders: Vec<Reminder>,
    /// Set when this event stands in for one occurrence of a repeating event,
    /// for example because only that one was moved.
    pub replaces: Option<Replaces>,
}

impl Event {
    pub fn new(calendar_id: CalendarId, title: impl Into<String>, time: EventTime) -> Self {
        Self {
            id: EventId::new(),
            calendar_id,
            title: title.into(),
            notes: String::new(),
            location: String::new(),
            time,
            repeat: None,
            reminders: Vec::new(),
            replaces: None,
        }
    }
}

/// Names one occurrence of a repeating event by when it was meant to start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replaces {
    pub series: EventId,
    /// In the series' own time zone. Midnight for all-day events.
    pub original_start: DateTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventTime {
    /// Keeps its time zone, so a 09:00 class stays at 09:00 when clocks change.
    Timed { start: ZonedDateTime, minutes: u32 },
    /// Belongs to calendar days, wherever the user is.
    AllDay { start: Date, days: u32 },
}

impl EventTime {
    /// The start as shown on a clock in the event's own time zone.
    pub fn local_start(&self) -> DateTime {
        match self {
            Self::Timed { start, .. } => start.datetime(),
            Self::AllDay { start, .. } => start.to_datetime(jiff::civil::Time::midnight()),
        }
    }

    /// The same length and time zone, at another local start.
    pub fn moved_to(&self, local_start: DateTime) -> Result<Self> {
        Ok(match self {
            Self::Timed { start, minutes } => Self::Timed {
                start: local_start.to_zoned_datetime(start.time_zone().clone())?,
                minutes: *minutes,
            },
            Self::AllDay { days, .. } => Self::AllDay {
                start: local_start.date(),
                days: *days,
            },
        })
    }

    /// The exact time covered. `tz` is where the user is, which decides when
    /// an all-day event begins and ends.
    pub fn interval(&self, tz: &TimeZone) -> Result<Interval> {
        Ok(match self {
            Self::Timed { start, minutes } => Interval::from_minutes(start.timestamp(), *minutes),
            Self::AllDay { start, days } => Interval {
                start: start.to_zoned_datetime(tz.clone())?.timestamp(),
                end: start
                    .checked_add(i64::from(*days).days())?
                    .to_zoned_datetime(tz.clone())?
                    .timestamp(),
            },
        })
    }

    pub(crate) fn rough_length(&self) -> SignedDuration {
        match self {
            Self::Timed { minutes, .. } => SignedDuration::from_mins((*minutes).into()),
            Self::AllDay { days, .. } => SignedDuration::from_hours(i64::from(*days) * 24),
        }
    }
}

/// An event at one specific time. A repeating event has many.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Occurrence {
    /// The event as stored. For a repeating event, its `time` is that of the
    /// first occurrence, so use the `time` of this struct instead.
    pub event: Event,
    pub time: EventTime,
}

impl Occurrence {
    /// Identifies this occurrence when moving or cancelling only this one.
    pub fn original_start(&self) -> DateTime {
        match &self.event.replaces {
            Some(replaces) => replaces.original_start,
            None => self.time.local_start(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mail {
    pub id: MailId,
    /// The `Message-ID` header, which stays the same between syncs.
    pub message_id: String,
    pub from_name: String,
    pub from_address: String,
    pub subject: String,
    pub body: String,
    pub received_at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
pub enum ItemId {
    Task(TaskId),
    Event(EventId),
    Mail(MailId),
}
