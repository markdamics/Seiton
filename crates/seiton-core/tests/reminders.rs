mod common;

use common::{World, at, range, ts, tz};
use seiton_core::{Event, EventTime, Recurrence, Reminder, Replaces, Store};

fn before(minutes: &[u32]) -> Vec<Reminder> {
    minutes
        .iter()
        .map(|&minutes_before| Reminder { minutes_before })
        .collect()
}

/// Times and titles of what is due, such as `12-28 12:50 Design review`.
fn due(store: &Store, from: &str, to: &str) -> Vec<String> {
    let due = store.reminders(range(from, to), &tz()).unwrap();
    due.iter()
        .map(|r| {
            let at = tz().to_datetime(r.at).strftime("%m-%d %H:%M");
            format!("{at} {}", r.title)
        })
        .collect()
}

#[test]
fn events_and_tasks_in_order() {
    let mut world = World::new();
    let mut event = world.new_event("Design review", "2026-12-28T13:00", 60);
    event.reminders = before(&[10, 60]);
    world.store.save_event(&event).unwrap();
    let mut task = world.task("Groceries", "2026-12-28T12:30", 45);
    task.reminders = before(&[0]);
    world.store.save_task(&task).unwrap();

    assert_eq!(
        due(&world.store, "2026-12-28T08:00", "2026-12-28T20:00"),
        [
            "12-28 12:00 Design review",
            "12-28 12:30 Groceries",
            "12-28 12:50 Design review",
        ]
    );
}

#[test]
fn back_to_back_ranges_give_each_reminder_once() {
    let mut world = World::new();
    let mut task = world.task("Groceries", "2026-12-28T12:30", 45);
    task.reminders = before(&[0]);
    world.store.save_task(&task).unwrap();

    let store = &world.store;
    assert!(due(store, "2026-12-28T12:00", "2026-12-28T12:30").is_empty());
    assert_eq!(due(store, "2026-12-28T12:30", "2026-12-28T13:00").len(), 1);
    // Also when the ranges meet a fraction of a second after it.
    assert_eq!(
        due(store, "2026-12-28T12:00", "2026-12-28T12:30:00.5").len(),
        1
    );
}

#[test]
fn done_and_unplanned_tasks_have_none() {
    let mut world = World::new();
    let mut done = world.task("Groceries", "2026-12-28T12:30", 45);
    done.reminders = before(&[0]);
    done.completed_at = Some(ts("2026-12-28T09:00"));
    world.store.save_task(&done).unwrap();
    let mut unplanned = world.new_task("Call the bank");
    unplanned.reminders = before(&[0]);
    world.store.save_task(&unplanned).unwrap();

    assert!(due(&world.store, "2026-12-28T00:00", "2026-12-29T00:00").is_empty());
}

#[test]
fn repeats_follow_the_moved_occurrence() {
    let mut world = World::new();
    let mut class = world.new_event("Class", "2026-12-28T09:00", 60);
    class.reminders = before(&[10]);
    class.repeat = Some(Recurrence::new("FREQ=DAILY").unwrap());
    world.store.save_event(&class).unwrap();
    let mut moved = world.new_event("Class", "2026-12-29T15:00", 60);
    moved.reminders = before(&[10]);
    moved.replaces = Some(Replaces {
        series: class.id,
        original_start: at("2026-12-29T09:00").datetime(),
    });
    world.store.save_event(&moved).unwrap();

    assert_eq!(
        due(&world.store, "2026-12-28T00:00", "2026-12-31T00:00"),
        [
            "12-28 08:50 Class",
            "12-29 14:50 Class",
            "12-30 08:50 Class"
        ]
    );
}

#[test]
fn all_day_events_count_from_midnight() {
    let mut world = World::new();
    let time = EventTime::AllDay {
        start: "2026-12-29".parse().unwrap(),
        days: 1,
    };
    let mut event = Event::new(world.calendar.id, "Birthday", time);
    event.reminders = before(&[6 * 60]);
    world.store.save_event(&event).unwrap();

    assert_eq!(
        due(&world.store, "2026-12-28T00:00", "2026-12-30T00:00"),
        ["12-28 18:00 Birthday"]
    );
}

#[test]
fn an_absurd_reminder_is_ignored() {
    let mut world = World::new();
    let mut event = world.new_event("Class", "2026-12-28T09:00", 60);
    event.reminders = before(&[u32::MAX, 10]);
    event.repeat = Some(Recurrence::new("FREQ=DAILY").unwrap());
    world.store.save_event(&event).unwrap();

    assert_eq!(
        due(&world.store, "2026-12-28T00:00", "2026-12-29T00:00"),
        ["12-28 08:50 Class"]
    );
}

#[test]
fn a_reminder_is_out_of_date_once_the_item_moved() {
    let mut world = World::new();
    let mut event = world.new_event("Class", "2026-12-28T09:00", 60);
    event.repeat = Some(seiton_core::Recurrence::new("FREQ=DAILY").unwrap());
    event.reminders = vec![Reminder { minutes_before: 0 }];
    world.store.save_event(&event).unwrap();
    let day = range("2026-12-29T00:00", "2026-12-30T00:00");
    let old = world.store.reminders(day, &tz()).unwrap().remove(0);
    event.title = "Lecture".into();
    world.store.save_event(&event).unwrap();
    let new = world.store.refresh_reminder(&old, &tz()).unwrap().unwrap();
    assert_eq!((&*new.title, new.time), ("Lecture", old.time));

    let occurrence = world.store.occurrences(day, &tz()).unwrap().remove(0);
    world.store.cancel_occurrence(&occurrence).unwrap();
    assert_eq!(world.store.refresh_reminder(&old, &tz()).unwrap(), None);
}
