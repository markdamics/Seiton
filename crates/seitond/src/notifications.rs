use std::{collections::HashMap, time::Duration};

use jiff::tz::TimeZone;
use seiton_core::DueReminder;
use zbus::{Connection, Variant, block_on, connection};

use crate::reminders::Notifier;

/// Leaves the time a popup stays up to the desktop.
const DEFAULT_TIMEOUT: i32 = -1;
const NORMAL_URGENCY: u8 = 1;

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
}

/// Shows reminders through the desktop's notification service.
///
/// That service also applies do not disturb: it holds back everything that
/// isn't critical, so reminders are sent with normal urgency.
#[derive(Default)]
pub struct Desktop {
    connection: Option<Connection>,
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
                    "x-office-calendar",
                    &reminder.title,
                    &body(reminder, tz),
                    &[],
                    HashMap::from([("urgency", NORMAL_URGENCY.into())]),
                    DEFAULT_TIMEOUT,
                )
                .await
        });
        if result.is_err() {
            // The connection may be the problem, so make a new one next time.
            self.connection = None;
        }
        result.map(drop)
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
    use seiton_core::{Interval, ItemId, TaskId};

    use super::*;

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
