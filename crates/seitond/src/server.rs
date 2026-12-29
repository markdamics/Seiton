use std::{
    error::Error,
    io::{self, BufRead, BufReader, Write},
    net::Shutdown,
    os::unix::net::{UnixListener, UnixStream},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{self, SyncSender},
    },
    thread,
    time::Duration,
};

use jiff::{Timestamp, ToSpan, ZonedDateTime, civil::Date, tz::TimeZone};
use seiton_api::{Agenda, Change, Request, ServerMessage};
use seiton_core::{
    Calendar, CalendarId, DueReminder, Event, Interval, ItemId, ListId, QuickAdd, Settings, Store,
    Task, TaskList,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{notifications::Action, reminders::Wake, secrets};

/// Messages that may wait for a client before it counts as stuck.
const QUEUE: usize = 64;

type Result<T, E = Box<dyn Error>> = std::result::Result<T, E>;

pub struct Server {
    pub store: Mutex<Store>,
    pub wake: Wake,
    subscribers: Mutex<Vec<Subscriber>>,
    /// The time that stands still in demo mode, or `None` for the real one.
    demo: Option<ZonedDateTime>,
}

struct Subscriber {
    queue: SyncSender<ServerMessage>,
    stream: Arc<UnixStream>,
}

/// Also works after a panic elsewhere: the store's transactions were rolled
/// back then, and nothing else here can be left half done.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Server {
    /// Makes sure there is a list and a calendar to add things to.
    pub fn new(mut store: Store, demo: Option<ZonedDateTime>) -> Result<Self> {
        default_list(&mut store)?;
        default_calendar(&mut store)?;
        Ok(Self {
            store: Mutex::new(store),
            wake: Wake::default(),
            subscribers: Mutex::default(),
            demo,
        })
    }

    fn now(&self) -> ZonedDateTime {
        self.demo.clone().unwrap_or_else(ZonedDateTime::now)
    }

    /// Serves every client on a thread of its own. Never returns.
    pub fn listen(self: &Arc<Self>, listener: &UnixListener) {
        for stream in listener.incoming() {
            let server = Arc::clone(self);
            let result = stream.and_then(|stream| {
                thread::Builder::new().spawn(move || {
                    // An error here only means that the client went away.
                    let _ = server.serve(stream);
                })
            });
            if let Err(error) = result {
                eprintln!("seitond: could not accept a client: {error}");
                // Most likely out of file descriptors; don't spin until then.
                thread::sleep(Duration::from_secs(1));
            }
        }
    }

    fn serve(&self, stream: UnixStream) -> io::Result<()> {
        let stream = Arc::new(stream);
        let (queue, messages) = mpsc::sync_channel::<ServerMessage>(QUEUE);
        thread::Builder::new().spawn({
            let stream = Arc::clone(&stream);
            move || {
                for message in messages {
                    let mut line = serde_json::to_string(&message).expect("messages are JSON");
                    line.push('\n');
                    if (&*stream).write_all(line.as_bytes()).is_err() {
                        // Ends the reading side as well.
                        let _ = stream.shutdown(Shutdown::Both);
                        break;
                    }
                }
            }
        })?;
        let result = self.answer(&stream, &queue);
        // This also drops the last sender but ours, so the writer can end.
        self.unsubscribe(&stream);
        result
    }

    /// Answers requests until the client hangs up.
    fn answer(
        &self,
        stream: &Arc<UnixStream>,
        queue: &SyncSender<ServerMessage>,
    ) -> io::Result<()> {
        for line in BufReader::new(&**stream).lines() {
            let reply = match parse(&line?) {
                Ok((id, request)) => {
                    if request == Request::Subscribe {
                        self.unsubscribe(stream);
                        lock(&self.subscribers).push(Subscriber {
                            queue: queue.clone(),
                            stream: Arc::clone(stream),
                        });
                    }
                    let changed = changes(&request);
                    match self.handle(request) {
                        Ok(result) => {
                            self.announce(changed);
                            ServerMessage::Result { id, result }
                        }
                        Err(error) => ServerMessage::Error {
                            id,
                            error: error.to_string(),
                        },
                    }
                }
                Err((id, error)) => ServerMessage::Error {
                    id,
                    error: format!("invalid request: {error}"),
                },
            };
            if queue.send(reply).is_err() {
                break;
            }
        }
        Ok(())
    }

    /// A button on a reminder was pressed.
    pub fn answer_reminder(&self, action: Action, reminder: DueReminder) {
        let now = self.now();
        match (action, reminder.item) {
            (Action::Done, ItemId::Task(id)) => {
                let result = lock(&self.store).complete_task(id, now.timestamp(), now.time_zone());
                match result {
                    Ok(_) => self.announce(&[Change::Tasks]),
                    Err(error) => eprintln!("seitond: could not mark a task done: {error}"),
                }
            }
            (Action::Done, _) => {}
            (Action::Snooze, _) => self.wake.snooze(reminder, now.timestamp()),
        }
    }

    fn unsubscribe(&self, stream: &Arc<UnixStream>) {
        lock(&self.subscribers).retain(|s| !Arc::ptr_eq(&s.stream, stream));
    }

    fn announce(&self, changed: &[Change]) {
        if changed.is_empty() {
            return;
        }
        self.wake.changed();
        lock(&self.subscribers).retain(|subscriber| {
            let message = ServerMessage::Changed {
                changed: changed.to_vec(),
            };
            let sent = subscriber.queue.try_send(message).is_ok();
            if !sent {
                // Rather than let it miss a change, make it connect again.
                let _ = subscriber.stream.shutdown(Shutdown::Both);
            }
            sent
        });
    }

    fn handle(&self, request: Request) -> Result<Value> {
        let now = self.now();
        let tz = now.time_zone();
        let store = || lock(&self.store);
        match request {
            Request::Version => json(env!("CARGO_PKG_VERSION")),
            Request::Subscribe => json(()),

            Request::Agenda { from, days } => {
                let range = days_from(from, days, tz)?;
                let store = store();
                json(Agenda {
                    occurrences: store.occurrences(range, tz)?,
                    tasks: store.planned_tasks(range, tz)?,
                })
            }
            Request::FreeTime { day } => json(store().free_time(day, tz)?),
            Request::SuggestStarts {
                day,
                minutes,
                limit,
            } => json(store().suggest_starts(day, minutes, now.timestamp(), limit, tz)?),
            Request::Search { kind, text, limit } => json(store().search(kind, &text, limit)?),

            Request::ParseQuickAdd { text, day } => {
                let week_start = store().settings()?.week_start;
                json(QuickAdd::parse_on(&text, day, &now, week_start))
            }
            Request::DraftTask { text, list_id, day } => {
                json(draft_task(&mut store(), &text, list_id, day, &now)?)
            }
            Request::DraftEvent {
                text,
                calendar_id,
                day,
            } => json(draft_event(&mut store(), &text, calendar_id, day, &now)?),
            Request::QuickAddTask { text, list_id } => {
                let mut store = store();
                let task = draft_task(&mut store, &text, list_id, None, &now)?;
                store.save_task(&task)?;
                json(task)
            }
            Request::QuickAddEvent { text, calendar_id } => {
                let mut store = store();
                let event = draft_event(&mut store, &text, calendar_id, None, &now)?;
                store.save_event(&event)?;
                json(event)
            }

            Request::Task { id } => json(store().task(id)?),
            Request::OpenTasks => json(store().open_tasks()?),
            Request::DoneTasks { since } => json(store().done_tasks(since)?),
            Request::SaveTask(task) => json(store().save_task(&task)?),
            Request::UpdateTask(edit) => json(store().update_task(&edit.before, &edit.after)?),
            Request::DeleteTask { id } => json(store().delete_task(id)?),
            Request::CompleteTask { id } => json(store().complete_task(id, now.timestamp(), tz)?),
            Request::ReopenTask { id } => json(store().reopen_task(id)?),
            Request::UndoComplete { before, next } => json(store().undo_complete(&before, &next)?),
            Request::PlanTask { id } => json(store().plan_task(id, now.timestamp(), tz)?),

            Request::Event { id } => json(store().event(id)?),
            Request::NextOccurrence { id } => {
                json(store().next_occurrence(id, now.timestamp(), tz)?)
            }
            Request::SaveEvent(event) => json(store().save_event(&event)?),
            Request::UpdateEvent(edit) => json(store().update_event(&edit.before, &edit.after)?),
            Request::DeleteEvent { id } => json(store().delete_event(id)?),
            Request::CancelOccurrence(occurrence) => json(store().cancel_occurrence(&occurrence)?),

            Request::Calendars => json(store().calendars()?),
            Request::SaveCalendar(calendar) => json(store().save_calendar(&calendar)?),
            Request::UpdateCalendar(edit) => {
                json(store().update_calendar(&edit.before, &edit.after)?)
            }
            Request::DeleteCalendar { id } => json(store().delete_calendar(id)?),
            Request::RestoreCalendar(deleted) => json(store().restore_calendar(&deleted)?),
            Request::Lists => json(store().lists()?),
            Request::SaveList(list) => json(store().save_list(&list)?),
            Request::DeleteList { id } => json(store().delete_list(id)?),
            Request::RestoreList(deleted) => json(store().restore_list(&deleted)?),
            Request::Mail { id } => json(store().mail(id)?),
            Request::Settings => json(store().settings()?),
            Request::SaveSettings(settings) => json(store().save_settings(&settings)?),
            Request::UpdateSettings(edit) => {
                json(store().update_settings(&edit.before, &edit.after)?)
            }

            Request::SetPassword { .. }
            | Request::HasPassword { .. }
            | Request::DeletePassword { .. }
                if self.demo.is_some() =>
            {
                Err("there are no passwords in demo mode".into())
            }
            // These can wait for the user, so they must not lock the store.
            Request::SetPassword { account, password } => {
                json(secrets::set_password(&account, &password)?)
            }
            Request::HasPassword { account } => json(secrets::has_password(&account)?),
            Request::DeletePassword { account } => json(secrets::delete_password(&account)?),
        }
    }
}

/// On failure, also gives the request's id if that much could be read.
fn parse(line: &str) -> Result<(Value, Request), (Value, serde_json::Error)> {
    let mut json: Value = serde_json::from_str(line).map_err(|e| (Value::Null, e))?;
    let id = json.get_mut("id").map(Value::take).unwrap_or_default();
    match Request::deserialize(json) {
        Ok(request) => Ok((id, request)),
        Err(error) => Err((id, error)),
    }
}

/// What a request changes when it succeeds.
fn changes(request: &Request) -> &'static [Change] {
    match request {
        Request::QuickAddTask { .. }
        | Request::SaveTask(_)
        | Request::UpdateTask(_)
        | Request::DeleteTask { .. }
        | Request::CompleteTask { .. }
        | Request::ReopenTask { .. }
        | Request::UndoComplete { .. }
        | Request::PlanTask { .. } => &[Change::Tasks],
        Request::QuickAddEvent { .. }
        | Request::SaveEvent(_)
        | Request::UpdateEvent(_)
        | Request::DeleteEvent { .. }
        | Request::CancelOccurrence(_) => &[Change::Events],
        Request::SaveCalendar(_) | Request::UpdateCalendar(_) => &[Change::Calendars],
        Request::DeleteCalendar { .. } | Request::RestoreCalendar(_) => {
            &[Change::Calendars, Change::Events]
        }
        Request::SaveList(_) => &[Change::Lists],
        Request::DeleteList { .. } | Request::RestoreList(_) => &[Change::Lists, Change::Tasks],
        Request::SaveSettings(_) | Request::UpdateSettings(_) => &[Change::Settings],
        Request::Version
        | Request::Subscribe
        | Request::Agenda { .. }
        | Request::FreeTime { .. }
        | Request::SuggestStarts { .. }
        | Request::Search { .. }
        | Request::ParseQuickAdd { .. }
        | Request::DraftTask { .. }
        | Request::DraftEvent { .. }
        | Request::Task { .. }
        | Request::OpenTasks
        | Request::DoneTasks { .. }
        | Request::Event { .. }
        | Request::NextOccurrence { .. }
        | Request::Calendars
        | Request::Lists
        | Request::Mail { .. }
        | Request::Settings
        | Request::SetPassword { .. }
        | Request::HasPassword { .. }
        | Request::DeletePassword { .. } => &[],
    }
}

fn json(value: impl Serialize) -> Result<Value> {
    Ok(serde_json::to_value(value)?)
}

/// The task described by `text`, not saved yet.
fn draft_task(
    store: &mut Store,
    text: &str,
    list_id: Option<ListId>,
    day: Option<Date>,
    now: &ZonedDateTime,
) -> Result<Task> {
    let settings = store.settings()?;
    let parsed = parse_titled(text, day, now, &settings)?;
    let list_id = match list_id {
        Some(id) => id,
        None => default_list(store)?,
    };
    Ok(parsed.into_task(list_id, now, &settings)?)
}

/// The event described by `text`, not saved yet.
fn draft_event(
    store: &mut Store,
    text: &str,
    calendar_id: Option<CalendarId>,
    day: Option<Date>,
    now: &ZonedDateTime,
) -> Result<Event> {
    let settings = store.settings()?;
    let parsed = parse_titled(text, day, now, &settings)?;
    let calendar_id = match calendar_id {
        Some(id) => id,
        None => default_calendar(store)?,
    };
    Ok(parsed.into_event(calendar_id, now.time_zone(), &settings)?)
}

fn parse_titled(
    text: &str,
    day: Option<Date>,
    now: &ZonedDateTime,
    settings: &Settings,
) -> Result<QuickAdd> {
    let parsed = QuickAdd::parse_on(text, day, now, settings.week_start);
    if parsed.title.is_empty() {
        return Err("it needs a title".into());
    }
    Ok(parsed)
}

fn days_from(from: Date, days: u16, tz: &TimeZone) -> Result<Interval> {
    let start =
        |day: Date| -> Result<Timestamp> { Ok(day.to_zoned_datetime(tz.clone())?.timestamp()) };
    Ok(Interval {
        start: start(from)?,
        end: start(from.checked_add(i64::from(days).days())?)?,
    })
}

/// The oldest list, so that adding another doesn't change where tasks go. Ids
/// start with the time they were made.
fn default_list(store: &mut Store) -> Result<ListId> {
    if let Some(id) = store.lists()?.iter().map(|list| list.id).min() {
        return Ok(id);
    }
    let list = TaskList::new("Tasks");
    store.save_list(&list)?;
    Ok(list.id)
}

/// The oldest calendar, like [`default_list`].
fn default_calendar(store: &mut Store) -> Result<CalendarId> {
    if let Some(id) = store.calendars()?.iter().map(|c| c.id).min() {
        return Ok(id);
    }
    let calendar = Calendar::new("Personal", "#5b8def");
    store.save_calendar(&calendar)?;
    Ok(calendar.id)
}
