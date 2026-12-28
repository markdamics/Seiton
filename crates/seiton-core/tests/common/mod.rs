#![allow(dead_code)] // Not every test file uses every helper.

use jiff::{Timestamp, ZonedDateTime, civil::DateTime, tz::TimeZone};
use seiton_core::{Calendar, Event, EventTime, Interval, Store, Task, TaskList};

pub fn tz() -> TimeZone {
    TimeZone::get("Europe/Budapest").unwrap()
}

/// `2026-12-28T10:55` in Budapest.
pub fn at(local: &str) -> ZonedDateTime {
    let local: DateTime = local.parse().unwrap();
    local.to_zoned_datetime(tz()).unwrap()
}

pub fn ts(local: &str) -> Timestamp {
    at(local).timestamp()
}

pub fn range(from: &str, to: &str) -> Interval {
    Interval {
        start: ts(from),
        end: ts(to),
    }
}

pub fn local(at: Timestamp) -> String {
    tz().to_datetime(at).strftime("%a %H:%M").to_string()
}

pub struct World {
    pub store: Store,
    pub list: TaskList,
    pub calendar: Calendar,
}

impl World {
    pub fn new() -> Self {
        let mut store = Store::open_in_memory(|| ts("2026-12-27T12:00")).unwrap();
        let list = TaskList::new("Home");
        let calendar = Calendar::new("Personal", "#8f4430");
        store.save_list(&list).unwrap();
        store.save_calendar(&calendar).unwrap();
        Self {
            store,
            list,
            calendar,
        }
    }

    /// The Monday and Tuesday drawn in the design.
    pub fn design_week() -> Self {
        let mut world = Self::new();
        world.task("Project proposal", "2026-12-28T10:30", 90);
        world.event("Design review", "2026-12-28T13:00", 60);
        world.event("Dentist", "2026-12-28T14:30", 45);
        world.task("Groceries", "2026-12-28T17:00", 45);
        world.task("Sign the lease", "2026-12-29T09:00", 45);
        world.task("Budget draft", "2026-12-29T10:00", 120);
        world.event("Lunch with Márk", "2026-12-29T12:30", 60);
        world.event("Call with Zsófi", "2026-12-29T15:00", 60);
        world
    }

    pub fn new_task(&self, title: &str) -> Task {
        Task::new(self.list.id, title, ts("2026-12-27T12:00"))
    }

    pub fn task(&mut self, title: &str, start: &str, minutes: u32) -> Task {
        let mut task = self.new_task(title);
        task.planned_at = Some(ts(start));
        task.minutes = Some(minutes);
        self.store.save_task(&task).unwrap();
        task
    }

    pub fn new_event(&self, title: &str, start: &str, minutes: u32) -> Event {
        let start = at(start);
        Event::new(self.calendar.id, title, EventTime::Timed { start, minutes })
    }

    pub fn event(&mut self, title: &str, start: &str, minutes: u32) -> Event {
        let event = self.new_event(title, start, minutes);
        self.store.save_event(&event).unwrap();
        event
    }
}
