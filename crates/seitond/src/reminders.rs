use std::{
    collections::VecDeque,
    fmt::Display,
    fs, io, mem,
    path::PathBuf,
    sync::{Condvar, Mutex},
    time::Duration,
};

use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use seiton_core::{DueReminder, Interval, Store};

use crate::server::lock;

/// Timers stand still while the computer sleeps, and the clock can be changed,
/// so look at the clock at least this often.
const LONGEST_WAIT: SignedDuration = SignedDuration::from_secs(20);
/// How far ahead reminders are read from the database at once.
const LOAD_AHEAD: SignedDuration = SignedDuration::from_hours(1);
/// Even an item without length gets its reminder if it is only this late.
const GRACE: SignedDuration = SignedDuration::from_mins(5);
const SNOOZE: SignedDuration = SignedDuration::from_mins(10);

pub trait Notifier {
    fn notify(&mut self, reminder: &DueReminder, tz: &TimeZone) -> zbus::Result<()>;
}

/// Wakes the reminder thread before its time.
#[derive(Default)]
pub struct Wake {
    state: Mutex<WakeState>,
    condvar: Condvar,
}

#[derive(Default)]
struct WakeState {
    changed: bool,
    stopped: bool,
    snoozed: Vec<DueReminder>,
}

impl Wake {
    /// Call this after changing anything that can have reminders.
    pub fn changed(&self) {
        lock(&self.state).changed = true;
        self.condvar.notify_one();
    }

    /// Shows a reminder again in a while.
    pub fn snooze(&self, reminder: DueReminder, now: Timestamp) {
        lock(&self.state).snoozed.push(DueReminder {
            at: now + SNOOZE,
            ..reminder
        });
        self.condvar.notify_one();
    }

    pub fn stop(&self) {
        lock(&self.state).stopped = true;
        self.condvar.notify_one();
    }

    fn wait(&self, longest: Duration) -> WakeState {
        let (mut state, _) = self
            .condvar
            .wait_timeout_while(lock(&self.state), longest, |s| {
                !s.changed && !s.stopped && s.snoozed.is_empty()
            })
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        WakeState {
            changed: mem::take(&mut state.changed),
            stopped: state.stopped,
            snoozed: mem::take(&mut state.snoozed),
        }
    }
}

pub struct Reminders<N> {
    notifier: N,
    /// Everything due before this has been dealt with.
    done_until: Timestamp,
    /// Keeps `done_until` between runs.
    file: PathBuf,
    upcoming: VecDeque<DueReminder>,
    /// Those to show again, at their new time.
    snoozed: Vec<DueReminder>,
    /// Keeps `snoozed` between runs.
    snoozed_file: PathBuf,
    /// How far `upcoming` reaches. `None` means it has to be loaded again.
    loaded_until: Option<Timestamp>,
}

impl<N: Notifier> Reminders<N> {
    pub fn new(notifier: N, file: PathBuf) -> Self {
        let now = Timestamp::now();
        let saved = fs::read_to_string(&file).ok();
        let done_until = saved.and_then(|text| text.trim().parse().ok());
        let snoozed_file = file.with_file_name("snoozed.json");
        let snoozed = fs::read_to_string(&snoozed_file).ok();
        let snoozed = snoozed.and_then(|text| serde_json::from_str(&text).ok());
        Self {
            notifier,
            snoozed: snoozed.unwrap_or_default(),
            snoozed_file,
            done_until: done_until.unwrap_or(now).min(now),
            file,
            upcoming: VecDeque::new(),
            loaded_until: None,
        }
    }

    /// Shows reminders until [`Wake::stop`].
    pub fn run(mut self, store: &Mutex<Store>, wake: &Wake) {
        loop {
            let wait = self.check(store, Timestamp::now(), &TimeZone::system());
            let seen = wake.wait(wait.try_into().unwrap_or_default());
            if !seen.snoozed.is_empty() {
                self.snoozed.extend(seen.snoozed);
                report("could not save the snoozed reminders", self.save_snoozed());
            }
            if seen.stopped {
                break;
            }
            if seen.changed {
                self.loaded_until = None;
            }
        }
        report("could not save the reminder state", self.save());
    }

    /// Shows what is due and returns how long to wait for the next check.
    fn check(&mut self, store: &Mutex<Store>, now: Timestamp, tz: &TimeZone) -> SignedDuration {
        self.check_snoozed(store, now, tz);
        let wait = self.check_upcoming(store, now, tz);
        // One that is still there after its time couldn't be shown.
        let snoozed = self.snoozed.iter().filter(|reminder| reminder.at > now);
        snoozed
            .map(|reminder| reminder.at.duration_since(now))
            .fold(wait, SignedDuration::min)
    }

    fn check_snoozed(&mut self, store: &Mutex<Store>, now: Timestamp, tz: &TimeZone) {
        let snoozed = mem::take(&mut self.snoozed);
        let (due, later): (Vec<_>, Vec<_>) = snoozed.into_iter().partition(|r| r.at <= now);
        self.snoozed = later;
        if due.is_empty() {
            return;
        }
        for reminder in due {
            let current = lock(store).refresh_reminder(&reminder, tz);
            let shown = match current {
                Ok(Some(current)) if now < current.time.end || now - current.at < GRACE => self
                    .notifier
                    .notify(&current, tz)
                    .map_err(|e| e.to_string()),
                Ok(_) => Ok(()),
                Err(error) => Err(error.to_string()),
            };
            if let Err(error) = shown {
                eprintln!("seitond: could not show a reminder again, will retry: {error}");
                self.snoozed.push(reminder);
            }
        }
        report("could not save the snoozed reminders", self.save_snoozed());
    }

    fn check_upcoming(
        &mut self,
        store: &Mutex<Store>,
        now: Timestamp,
        tz: &TimeZone,
    ) -> SignedDuration {
        let clock_went_back = now < self.done_until;
        if clock_went_back {
            self.done_until = now;
        }
        if clock_went_back || self.loaded_until.is_none_or(|until| until <= now) {
            let end = now + LOAD_AHEAD;
            let range = Interval {
                start: self.done_until,
                end,
            };
            match lock(store).reminders(range, tz) {
                Ok(reminders) => {
                    self.upcoming = reminders.into();
                    self.loaded_until = Some(end);
                }
                Err(error) => {
                    eprintln!("seitond: could not read reminders: {error}");
                    self.loaded_until = None;
                    return LONGEST_WAIT;
                }
            }
        }

        let mut shown = false;
        let mut failed = false;
        while let Some(next) = self.upcoming.front()
            && next.at < now
        {
            if is_useful(next, now) {
                if let Err(error) = self.notifier.notify(next, tz) {
                    eprintln!("seitond: could not show a reminder, will try again: {error}");
                    self.done_until = next.at;
                    failed = true;
                    break;
                }
                shown = true;
            }
            self.upcoming.pop_front();
        }
        if !failed {
            self.done_until = now;
        }
        if shown {
            // Saved right away, so that a crash can't show them again.
            report("could not save the reminder state", self.save());
        }
        match self.upcoming.front() {
            Some(next) if !failed => {
                // Only what is due before `now` is shown, hence a bit later.
                let wait = next.at.duration_since(now) + SignedDuration::from_millis(1);
                wait.min(LONGEST_WAIT)
            }
            _ => LONGEST_WAIT,
        }
    }

    fn save_snoozed(&self) -> io::Result<()> {
        fs::write(&self.snoozed_file, serde_json::to_string(&self.snoozed)?)
    }

    fn save(&self) -> io::Result<()> {
        fs::write(&self.file, self.done_until.to_string())
    }
}

/// After sleep or a restart, reminders can be late. Those for something that
/// is over by now would only be noise.
fn is_useful(reminder: &DueReminder, now: Timestamp) -> bool {
    let time = reminder.time;
    now < time.end || now.duration_since(time.start) < GRACE
}

fn report(what: &str, result: Result<(), impl Display>) {
    if let Err(error) = result {
        eprintln!("seitond: {what}: {error}");
    }
}

#[cfg(test)]
mod tests {
    use seiton_core::{ItemId, Reminder, Task, TaskList};

    use super::*;

    #[derive(Default)]
    struct Fake {
        shown: Vec<String>,
        broken: bool,
    }

    impl Notifier for Fake {
        fn notify(&mut self, reminder: &DueReminder, _: &TimeZone) -> zbus::Result<()> {
            if self.broken {
                return Err(zbus::Error::Failure("no notification service".into()));
            }
            self.shown.push(reminder.title.clone());
            Ok(())
        }
    }

    struct Setup {
        store: Mutex<Store>,
        list: TaskList,
        reminders: Reminders<Fake>,
        _folder: tempfile::TempDir,
    }

    fn ts(time: &str) -> Timestamp {
        format!("2026-12-28T{time}Z").parse().unwrap()
    }

    impl Setup {
        /// As if everything up to `time` was dealt with.
        fn new(time: &str) -> Self {
            let mut store = Store::open_in_memory(Timestamp::now).unwrap();
            let list = TaskList::new("Home");
            store.save_list(&list).unwrap();
            let folder = tempfile::tempdir().unwrap();
            let file = folder.path().join("reminded-until");
            fs::write(&file, ts(time).to_string()).unwrap();
            let mut reminders = Reminders::new(Fake::default(), file);
            // The tests may run before that day.
            reminders.done_until = ts(time);
            Self {
                store: Mutex::new(store),
                list,
                reminders,
                _folder: folder,
            }
        }

        fn task(&mut self, title: &str, start: &str, minutes: u32) {
            let mut task = Task::new(self.list.id, title, ts("00:00:00"));
            task.planned_at = Some(ts(start));
            task.minutes = Some(minutes);
            task.reminders = vec![Reminder { minutes_before: 0 }];
            lock(&self.store).save_task(&task).unwrap();
            self.reminders.loaded_until = None;
        }

        fn check(&mut self, now: &str) -> SignedDuration {
            self.reminders.check(&self.store, ts(now), &TimeZone::UTC)
        }

        fn shown(&self) -> &[String] {
            &self.reminders.notifier.shown
        }
    }

    #[test]
    fn shows_each_reminder_once_and_waits_for_the_next() {
        let mut setup = Setup::new("08:00:00");
        setup.task("Groceries", "09:00:00", 45);
        assert_eq!(setup.check("08:30:00"), LONGEST_WAIT);
        assert_eq!(setup.check("08:59:50").as_secs(), 10);
        assert!(setup.shown().is_empty());
        setup.check("09:00:00.001");
        assert_eq!(setup.shown(), ["Groceries"]);
        // Also after everything is read again.
        setup.task("Laundry", "09:00:30", 10);
        setup.check("09:00:20");
        setup.check("09:01:00");
        setup.check("10:30:00");
        assert_eq!(setup.shown(), ["Groceries", "Laundry"]);
    }

    #[test]
    fn after_sleep_only_shows_what_is_not_over() {
        let mut setup = Setup::new("08:00:00");
        setup.task("Over", "09:00:00", 45);
        setup.task("Still on", "09:30:00", 90);
        setup.task("No length", "09:58:00", 0);
        setup.check("08:30:00");
        setup.check("10:00:00");
        assert_eq!(setup.shown(), ["Still on", "No length"]);
    }

    #[test]
    fn tries_again_until_the_desktop_is_ready() {
        let mut setup = Setup::new("08:00:00");
        setup.task("Groceries", "09:00:00", 45);
        setup.reminders.notifier.broken = true;
        assert_eq!(setup.check("09:00:01"), LONGEST_WAIT);
        setup.reminders.loaded_until = None;
        setup.check("09:00:21");
        setup.reminders.notifier.broken = false;
        setup.check("09:00:41");
        setup.check("09:01:01");
        assert_eq!(setup.shown(), ["Groceries"]);
    }

    #[test]
    fn a_clock_set_back_does_not_lose_reminders() {
        let mut setup = Setup::new("08:00:00");
        setup.task("Groceries", "09:00:00", 45);
        setup.check("20:00:00");
        assert!(setup.shown().is_empty());
        setup.check("08:30:00");
        setup.check("09:00:01");
        assert_eq!(setup.shown(), ["Groceries"]);
    }

    #[test]
    fn snoozing_shows_it_again_unless_it_is_dealt_with() {
        let mut setup = Setup::new("08:00:00");
        setup.task("Groceries", "09:00:00", 5);
        setup.check("09:00:01");
        let shown = |setup: &Setup| setup.shown().len();
        let reminder = |setup: &Setup| {
            let day = Interval {
                start: ts("00:00:00"),
                end: ts("23:59:59"),
            };
            let store = lock(&setup.store);
            store.reminders(day, &TimeZone::UTC).unwrap()[0].clone()
        };
        let snooze = |setup: &mut Setup, now: &str| {
            let wake = Wake::default();
            wake.snooze(reminder(setup), ts(now));
            let seen = wake.wait(Duration::from_secs(60));
            setup.reminders.snoozed.extend(seen.snoozed);
        };

        snooze(&mut setup, "09:00:30");
        assert_eq!(setup.check("09:10:20").as_secs(), 10);
        assert_eq!(shown(&setup), 1);
        // Although the five minutes that it takes are over.
        setup.check("09:10:30");
        assert_eq!(shown(&setup), 2);
        setup.check("09:30:00");
        assert_eq!(shown(&setup), 2);

        // It waits for the desktop, without keeping the computer busy.
        snooze(&mut setup, "09:30:00");
        setup.reminders.notifier.broken = true;
        assert_eq!(setup.check("09:40:00"), LONGEST_WAIT);
        setup.reminders.notifier.broken = false;
        // Also after a restart.
        let file = setup.reminders.file.clone();
        setup.reminders = Reminders::new(Fake::default(), file);
        setup.reminders.done_until = ts("09:40:00");
        setup.check("09:40:20");
        assert_eq!(setup.shown(), ["Groceries"]);

        snooze(&mut setup, "09:41:00");
        let ItemId::Task(id) = reminder(&setup).item else {
            panic!("not a task");
        };
        let mut store = lock(&setup.store);
        store
            .complete_task(id, ts("09:45:00"), &TimeZone::UTC)
            .unwrap();
        drop(store);
        setup.check("09:51:00");
        assert_eq!(shown(&setup), 1);
        assert!(setup.reminders.snoozed.is_empty());
    }

    #[test]
    fn a_restart_shows_nothing_twice() {
        let mut setup = Setup::new("08:00:00");
        setup.task("Groceries", "09:00:00", 45);
        setup.check("09:00:01");
        let saved = fs::read_to_string(&setup.reminders.file).unwrap();
        assert_eq!(saved.parse::<Timestamp>().unwrap(), ts("09:00:01"));
    }
}
