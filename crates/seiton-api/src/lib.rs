//! What `seitond` and its clients say to each other over the Unix socket.
//!
//! Every message is one line of JSON; `docs/api.md` describes the format for
//! clients that aren't written in Rust.

mod client;

use std::{env, io, path::PathBuf};

use jiff::{Timestamp, civil::Date};
use seiton_core::{
    Calendar, CalendarId, Event, EventId, ListId, MailId, Occurrence, SearchKind, Settings, Task,
    TaskId, TaskList,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use client::{Client, ClientError};

/// Where `seitond` listens.
pub fn socket_path() -> io::Result<PathBuf> {
    let dir = env::var_os("XDG_RUNTIME_DIR")
        .filter(|dir| !dir.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "XDG_RUNTIME_DIR is not set"))?;
    Ok(PathBuf::from(dir).join("seiton.sock"))
}

/// Everything a client can ask for. The comments give the type of the result;
/// requests without one return `null`.
///
/// Dates are in the time zone of the computer that runs `seitond`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum Request {
    /// The version of `seitond`, as a string.
    Version,
    /// From now on, also send a [`ServerMessage::Changed`] after every change.
    Subscribe,

    /// [`Agenda`]
    Agenda {
        from: Date,
        days: u16,
    },
    /// A list of [`Interval`](seiton_core::Interval)
    FreeTime {
        day: Date,
    },
    /// A list of [`Timestamp`], none in the past
    SuggestStarts {
        day: Date,
        minutes: u32,
        limit: usize,
    },
    /// A list of [`SearchHit`](seiton_core::SearchHit)
    Search {
        kind: SearchKind,
        text: String,
        limit: u32,
    },

    /// [`QuickAdd`](seiton_core::QuickAdd): how the text is understood, without saving anything
    ParseQuickAdd {
        text: String,
    },
    /// The new [`Task`]. Without a list, it goes to the oldest one.
    QuickAddTask {
        text: String,
        list_id: Option<ListId>,
    },
    /// The new [`Event`]. Without a calendar, it goes to the oldest one.
    QuickAddEvent {
        text: String,
        calendar_id: Option<CalendarId>,
    },

    /// [`Task`] or `null`
    Task {
        id: TaskId,
    },
    /// A list of [`Task`]
    OpenTasks,
    /// A list of [`Task`]
    DoneTasks {
        since: Timestamp,
    },
    /// For new tasks, and to bring back a deleted one.
    SaveTask(Task),
    /// The [`Task`] with the edit applied
    UpdateTask(Box<Edit<Task>>),
    DeleteTask {
        id: TaskId,
    },
    /// If the task repeats, the next [`Task`], or else `null`
    CompleteTask {
        id: TaskId,
    },
    ReopenTask {
        id: TaskId,
    },
    /// Plans the task in the first free time. The [`Timestamp`], or `null` if
    /// nothing is free.
    PlanTask {
        id: TaskId,
    },

    /// [`Event`] or `null`
    Event {
        id: EventId,
    },
    /// The [`EventId`] under which it is stored. That is the one it came with,
    /// unless the event replaces one occurrence of another.
    SaveEvent(Event),
    /// The [`Event`] with the edit applied
    UpdateEvent(Box<Edit<Event>>),
    /// For a repeating event, this deletes every occurrence.
    DeleteEvent {
        id: EventId,
    },
    /// Deletes one occurrence, given as it was in an [`Agenda`].
    CancelOccurrence(Box<Occurrence>),

    /// A list of [`Calendar`]
    Calendars,
    SaveCalendar(Calendar),
    /// The [`Calendar`] with the edit applied
    UpdateCalendar(Edit<Calendar>),
    /// Also deletes the calendar's events.
    DeleteCalendar {
        id: CalendarId,
    },
    /// A list of [`TaskList`]
    Lists,
    SaveList(TaskList),
    /// Also deletes the list's tasks.
    DeleteList {
        id: ListId,
    },
    /// [`Mail`](seiton_core::Mail) or `null`
    Mail {
        id: MailId,
    },
    /// [`Settings`]
    Settings,
    SaveSettings(Settings),
    /// The [`Settings`] with the edit applied
    UpdateSettings(Edit<Settings>),

    /// Stores an account's password in the Secret Service. This can wait for
    /// the user to unlock it. There is no request that returns a password.
    SetPassword {
        account: String,
        password: String,
    },
    /// Whether a password is stored for the account, as a boolean
    HasPassword {
        account: String,
    },
    DeletePassword {
        account: String,
    },
}

/// A change the user made to an item. Only what differs between the two is
/// changed, so whatever else happened to the item since it was opened is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edit<T> {
    /// The item as the app got it, before the user changed anything.
    pub before: T,
    pub after: T,
}

/// What happens in some range of days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agenda {
    pub occurrences: Vec<Occurrence>,
    /// Planned for these days, done or not.
    pub tasks: Vec<Task>,
}

/// Something that was changed, so what a client knows about it is out of date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Tasks,
    Events,
    Lists,
    Calendars,
    Settings,
}

/// One line from `seitond`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ServerMessage {
    /// Only sent after [`Request::Subscribe`].
    Changed {
        changed: Vec<Change>,
    },
    /// `id` is whatever the request had, or `null` if it had none.
    Error {
        id: Value,
        error: String,
    },
    Result {
        id: Value,
        result: Value,
    },
}
