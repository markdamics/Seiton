use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use futures_util::StreamExt;
use jiff::tz::TimeZone;
use seiton_core::{DueReminder, ItemId};
use zbus::{Connection, Variant, block_on, connection};

use crate::{reminders::Notifier, server::lock};

/// Leaves the time a popup stays up to the desktop.
const DEFAULT_TIMEOUT: i32 = -1;
const NORMAL_URGENCY: u8 = 1;

/// Every program hears about every button, so these must not look like those
/// of another one.
const DONE: &str = "seiton-done";
const SNOOZE: &str = "seiton-snooze";
/// Notifications that may still be open. Buttons on older ones do nothing.
const REMEMBER: usize = 100;

/// A button on a reminder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Done,
    Snooze,
}

type OnAction = Arc<dyn Fn(Action, DueReminder) + Send + Sync>;
/// The reminders shown last, with the ids of their notifications.
type Shown = Arc<Mutex<VecDeque<(u32, DueReminder)>>>;

#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
trait Notifications {
    // Early in a login the shell may not be up yet. Without `no_autostart`,
    // D-Bus could then start another notification service that takes its place.
    #[zbus(no_autostart)]
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, Variant<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;

    #[zbus(signal)]
    fn action_invoked(&self, id: u32, action_key: &str) -> zbus::Result<()>;
}

/// Shows reminders through the desktop's notification service.
///
/// That service also applies do not disturb: it holds back everything that
/// isn't critical, so reminders are sent with normal urgency.
pub struct Desktop {
    connection: Option<Connection>,
    /// Whether a thread waits for buttons on this connection.
    listening: bool,
    shown: Shown,
    on_action: OnAction,
}

impl Desktop {
    /// `on_action` is called on another thread.
    pub fn new(on_action: impl Fn(Action, DueReminder) + Send + Sync + 'static) -> Self {
        Self {
            connection: None,
            listening: false,
            shown: Shown::default(),
            on_action: Arc::new(on_action),
        }
    }

    /// Waits for buttons until the connection is closed.
    fn listen(&mut self) {
        let Some(connection) = self.connection.clone() else {
            return;
        };
        let (shown, on_action) = (Arc::clone(&self.shown), Arc::clone(&self.on_action));
        let started = thread::Builder::new().spawn(move || {
            let result = block_on(async {
                let proxy = NotificationsProxy::new(&connection).await?;
                let mut signals = proxy.receive_action_invoked().await?;
                while let Some(signal) = signals.next().await {
                    let args = signal.args()?;
                    if let Some((action, reminder)) =
                        pressed(&lock(&shown), args.id, args.action_key)
                    {
                        on_action(action, reminder);
                    }
                }
                zbus::Result::Ok(())
            });
            if let Err(error) = result {
                eprintln!("seitond: buttons on reminders don't work: {error}");
            }
        });
        self.listening = started.is_ok();
    }
}

fn pressed(
    shown: &VecDeque<(u32, DueReminder)>,
    id: u32,
    key: &str,
) -> Option<(Action, DueReminder)> {
    let action = match key {
        DONE => Action::Done,
        SNOOZE => Action::Snooze,
        _ => return None,
    };
    // Ids start over when the desktop shell restarts, so the latest counts.
    let (_, reminder) = shown.iter().rev().find(|(shown, _)| *shown == id)?;
    Some((action, reminder.clone()))
}

/// The buttons, each as its key and its text.
fn actions(reminder: &DueReminder) -> &'static [&'static str] {
    match reminder.item {
        ItemId::Task(_) => &[DONE, "Done", SNOOZE, "Snooze 10 min"],
        _ => &[SNOOZE, "Snooze 10 min"],
    }
}

impl Notifier for Desktop {
    fn notify(&mut self, reminder: &DueReminder, tz: &TimeZone) -> zbus::Result<()> {
        let result = block_on(async {
            let connection = match &self.connection {
                Some(connection) => connection,
                None => {
                    let new = connection::Builder::session()
                        .method_timeout(Duration::from_secs(5))
                        .build()
                        .await?;
                    self.connection.insert(new)
                }
            };
            NotificationsProxy::new(connection)
                .await?
                .notify(
                    "Seiton",
                    0,
                    "seiton",
                    &reminder.title,
                    &body(reminder, tz),
                    actions(reminder),
                    HashMap::from([("urgency", NORMAL_URGENCY.into())]),
                    DEFAULT_TIMEOUT,
                )
                .await
        });
        match result {
            Ok(id) => {
                let mut shown = lock(&self.shown);
                shown.push_back((id, reminder.clone()));
                if shown.len() > REMEMBER {
                    shown.pop_front();
                }
                drop(shown);
                if !self.listening {
                    self.listen();
                }
                Ok(())
            }
            Err(error) => {
                // The connection may be the problem, so make a new one next
                // time. Closing this one also ends the thread that listens.
                if let Some(connection) = self.connection.take() {
                    let _ = block_on(connection.close());
                }
                self.listening = false;
                Err(error)
            }
        }
    }
}

/// When and where, such as `Mon 28 Dec, 13:00–14:00` and `Room 2` below it.
fn body(reminder: &DueReminder, tz: &TimeZone) -> String {
    let start = tz.to_datetime(reminder.time.start);
    let day = start.strftime("%a %-d %b");
    let mut body = if reminder.all_day {
        format!("{day}, all day")
    } else {
        let end = tz.to_datetime(reminder.time.end);
        format!(
            "{day}, {}–{}",
            start.strftime("%H:%M"),
            end.strftime("%H:%M")
        )
    };
    if !reminder.location.is_empty() {
        body.push('\n');
        body.push_str(&escape(&reminder.location));
    }
    body
}

/// Bodies may contain markup, so plain text has to be escaped.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use seiton_core::{EventId, Interval, TaskId};

    use super::*;

    #[test]
    fn buttons_belong_to_the_latest_notification_with_that_id() {
        let start = "2026-12-28T12:00:00Z".parse().unwrap();
        let reminder = |title: &str, item| DueReminder {
            at: start,
            item,
            title: title.into(),
            location: String::new(),
            time: Interval::from_minutes(start, 60),
            all_day: false,
        };
        let task = reminder("Task", ItemId::Task(TaskId::new()));
        let event = reminder("Event", ItemId::Event(EventId::new()));
        assert!(actions(&task).contains(&DONE));
        assert!(!actions(&event).contains(&DONE));

        let shown = VecDeque::from([(1, task.clone()), (2, task.clone()), (1, event.clone())]);
        assert_eq!(pressed(&shown, 1, SNOOZE), Some((Action::Snooze, event)));
        assert_eq!(pressed(&shown, 2, DONE), Some((Action::Done, task)));
        assert_eq!(pressed(&shown, 2, "default"), None);
        assert_eq!(pressed(&shown, 3, DONE), None);
    }

    #[test]
    fn body_says_when_and_where() {
        let start = "2026-12-28T12:00:00Z".parse().unwrap();
        let mut reminder = DueReminder {
            at: start,
            item: ItemId::Task(TaskId::new()),
            title: "Design review".into(),
            location: "Room <2> & hall".into(),
            time: Interval::from_minutes(start, 60),
            all_day: false,
        };
        let tz = TimeZone::get("Europe/Budapest").unwrap();
        assert_eq!(
            body(&reminder, &tz),
            "Mon 28 Dec, 13:00–14:00\nRoom &lt;2&gt; &amp; hall"
        );
        reminder.all_day = true;
        reminder.location.clear();
        assert_eq!(body(&reminder, &tz), "Mon 28 Dec, all day");
    }
}
