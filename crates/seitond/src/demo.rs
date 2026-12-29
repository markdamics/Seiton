//! Demo mode: a made-up plan at a time that stands still, for screenshots and
//! for trying the app. `linux/demo` starts everything for it.

use std::{env, error::Error};

use jiff::{
    SignedDuration, Timestamp, ToSpan, ZonedDateTime,
    civil::{Date, DateTime, Time, time},
    tz::TimeZone,
};
use seiton_core::{
    Calendar, CalendarId, Event, EventTime, ListId, Recurrence, Reminder, Step, Store, Task,
    TaskList,
};

type Result<T, E = Box<dyn Error>> = std::result::Result<T, E>;

/// Turns demo mode on and says what time it is there, such as
/// 2027-01-13T10:50. The app reads it too.
const VARIABLE: &str = "SEITON_DEMO";

/// The id of the task that `linux/demo` selects for a screenshot.
const RELEASE_NOTES: &str = "019bb000-0000-7000-8000-000000000001";

/// The time in demo mode, or `None` if it is off.
pub fn time_from_env() -> Result<Option<ZonedDateTime>> {
    let Some(text) = env::var_os(VARIABLE).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    let time: DateTime = text
        .to_str()
        .and_then(|text| text.parse().ok())
        .ok_or_else(|| format!("{VARIABLE} must be a time such as 2027-01-13T10:50"))?;
    Ok(Some(time.to_zoned_datetime(TimeZone::system())?))
}

/// Keeps nothing on disk.
pub fn store(now: &ZonedDateTime) -> Result<Store> {
    let clock = now.timestamp();
    let mut store = Store::open_in_memory(move || clock)?;
    Plan {
        store: &mut store,
        now,
    }
    .fill()?;
    Ok(store)
}

/// Days are counted from today, so that every weekday looks lived in.
struct Plan<'a> {
    store: &'a mut Store,
    now: &'a ZonedDateTime,
}

impl Plan<'_> {
    fn fill(&mut self) -> Result<()> {
        self.events()?;
        self.tasks()
    }

    fn events(&mut self) -> Result<()> {
        let personal = self.calendar("Personal", "#5b8def")?;
        let work = self.calendar("Work", "#e08a4f")?;
        let sport = self.calendar("Sport", "#4fae7b")?;
        let family = self.calendar("Family", "#b57be0")?;

        // Repeating, so that every week and month has something in it.
        let long_ago = -8 * 7;
        for (calendar, title, day, start, minutes, rule, place) in [
            (
                work,
                "Team standup",
                long_ago,
                time(9, 15, 0, 0),
                15,
                "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
                "",
            ),
            (
                sport,
                "Climbing",
                long_ago - 1,
                time(18, 30, 0, 0),
                90,
                "FREQ=WEEKLY",
                "Boulder hall",
            ),
            (
                personal,
                "Portuguese class",
                long_ago + 1,
                time(18, 0, 0, 0),
                90,
                "FREQ=WEEKLY",
                "Language school",
            ),
            (
                sport,
                "Morning run",
                long_ago + 3,
                time(9, 0, 0, 0),
                45,
                "FREQ=WEEKLY",
                "River path",
            ),
            (
                family,
                "Call grandma",
                long_ago + 4,
                time(17, 0, 0, 0),
                30,
                "FREQ=WEEKLY;INTERVAL=2",
                "",
            ),
        ] {
            let mut event = self.event(calendar, title, day, start, minutes)?;
            event.repeat = Some(Recurrence::new(rule)?);
            event.location = place.into();
            self.store.save_event(&event)?;
        }

        for (calendar, title, day, start, minutes, place) in [
            (work, "Sprint planning", -2, time(10, 0, 0, 0), 90, "Room 2"),
            (work, "Interview", -1, time(11, 0, 0, 0), 60, "Room 4"),
            (work, "Design review", 0, time(10, 30, 0, 0), 60, "Room 2"),
            (
                personal,
                "Lunch with Anna",
                0,
                time(12, 30, 0, 0),
                60,
                "Café Central",
            ),
            (
                personal,
                "Dentist",
                0,
                time(16, 0, 0, 0),
                30,
                "12 Mill Street",
            ),
            (work, "Project demo", 1, time(14, 0, 0, 0), 45, "Main hall"),
            (work, "Budget meeting", 2, time(10, 0, 0, 0), 60, "Room 1"),
            (
                personal,
                "Dinner with Tom",
                2,
                time(19, 0, 0, 0),
                120,
                "Trattoria Roma",
            ),
            (work, "Workshop", -8, time(13, 0, 0, 0), 180, "Main hall"),
            (personal, "Haircut", -6, time(16, 30, 0, 0), 45, ""),
            (family, "School play", 8, time(17, 0, 0, 0), 90, ""),
            (personal, "Concert", 9, time(20, 0, 0, 0), 150, "City hall"),
            (work, "Retrospective", 12, time(15, 0, 0, 0), 60, "Room 2"),
        ] {
            let mut event = self.event(calendar, title, day, start, minutes)?;
            event.location = place.into();
            if title == "Design review" {
                event.notes = "Go through the new onboarding screens.".into();
            }
            self.store.save_event(&event)?;
        }

        for (calendar, title, day, days) in [
            (family, "Mia's birthday", 1, 1),
            (sport, "Ski weekend", 10, 2),
            (family, "Parents visiting", -11, 3),
        ] {
            let start = self.day(day)?;
            let time = EventTime::AllDay { start, days };
            self.store.save_event(&Event::new(calendar, title, time))?;
        }
        Ok(())
    }

    fn tasks(&mut self) -> Result<()> {
        let home = self.list("Home")?;
        let work = self.list("Work")?;

        for (list, title, day, start, minutes) in [
            (work, "Prepare the interview", -1, time(9, 45, 0, 0), 45),
            (home, "Water the plants", 0, time(8, 0, 0, 0), 15),
            (work, "Answer support mail", 0, time(9, 45, 0, 0), 30),
        ] {
            let mut task = self.task(list, title);
            let start = self.at(day, start)?;
            task.planned_at = Some(start);
            task.minutes = Some(minutes);
            task.completed_at = Some(start.checked_add(SignedDuration::from_mins(minutes.into()))?);
            self.store.save_task(&task)?;
        }

        let mut late = self.task(home, "Book train tickets");
        late.planned_at = Some(self.at(-1, time(17, 0, 0, 0))?);
        late.minutes = Some(20);
        self.store.save_task(&late)?;

        let mut notes = self.task(work, "Write the release notes");
        notes.id = RELEASE_NOTES.parse()?;
        notes.planned_at = Some(self.at(0, time(13, 45, 0, 0))?);
        notes.minutes = Some(60);
        notes.due = Some(self.day(2)?);
        notes.notes = "Short, and with a picture of the new calendar.".into();
        notes.reminders = vec![Reminder { minutes_before: 0 }];
        notes.steps = steps(&[
            "Collect the changes",
            "Write a draft",
            "Ask Lena to read it",
        ]);
        notes.steps[0].done = true;
        self.store.save_task(&notes)?;

        for (list, title, day, start, minutes) in [
            (home, "Call the bank", 0, time(15, 0, 0, 0), 20),
            (home, "Groceries", 0, time(17, 30, 0, 0), 45),
            (work, "Practice the demo", 1, time(10, 0, 0, 0), 60),
            (home, "Wrap the present", 1, time(16, 0, 0, 0), 20),
            (work, "Weekly review", 2, time(15, 30, 0, 0), 30),
            (home, "Clean the kitchen", 3, time(11, 0, 0, 0), 60),
        ] {
            let mut task = self.task(list, title);
            task.planned_at = Some(self.at(day, start)?);
            task.minutes = Some(minutes);
            match title {
                "Groceries" => task.steps = steps(&["Bread", "Tomatoes", "Coffee"]),
                "Weekly review" => task.repeat = Some(Recurrence::new("FREQ=WEEKLY")?),
                _ => {}
            }
            self.store.save_task(&task)?;
        }

        let mut bill = self.task(home, "Pay the electricity bill");
        bill.planned_day = Some(self.day(0)?);
        self.store.save_task(&bill)?;

        for (list, title, minutes, due) in [
            (home, "Renew the passport", 30, Some(12)),
            (work, "Read the security report", 45, Some(5)),
            (home, "Fix the bike light", 20, None),
            (home, "Sort the holiday photos", 60, None),
        ] {
            let mut task = self.task(list, title);
            task.minutes = Some(minutes);
            task.due = due.map(|days| self.day(days)).transpose()?;
            self.store.save_task(&task)?;
        }
        Ok(())
    }

    fn calendar(&mut self, name: &str, color: &str) -> Result<CalendarId> {
        let calendar = Calendar::new(name, color);
        self.store.save_calendar(&calendar)?;
        Ok(calendar.id)
    }

    fn list(&mut self, name: &str) -> Result<ListId> {
        let list = TaskList::new(name);
        self.store.save_list(&list)?;
        Ok(list.id)
    }

    fn event(
        &self,
        calendar: CalendarId,
        title: &str,
        day: i32,
        start: Time,
        minutes: u32,
    ) -> Result<Event> {
        let start = self
            .day(day)?
            .to_datetime(start)
            .to_zoned_datetime(self.now.time_zone().clone())?;
        let mut event = Event::new(calendar, title, EventTime::Timed { start, minutes });
        event.reminders = vec![Reminder { minutes_before: 10 }];
        Ok(event)
    }

    fn task(&self, list: ListId, title: &str) -> Task {
        Task::new(list, title, self.now.timestamp())
    }

    fn day(&self, days: i32) -> Result<Date> {
        Ok(self.now.date().checked_add(days.days())?)
    }

    fn at(&self, day: i32, at: Time) -> Result<Timestamp> {
        let local = self.day(day)?.to_datetime(at);
        Ok(local
            .to_zoned_datetime(self.now.time_zone().clone())?
            .timestamp())
    }
}

fn steps(titles: &[&str]) -> Vec<Step> {
    titles.iter().map(|title| Step::new(*title)).collect()
}
