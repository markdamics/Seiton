mod common;

use common::{World, at, local, range, ts, tz};
use jiff::{Timestamp, civil::date, tz::TimeZone};
use seiton_core::{
    Event, EventTime, Interval, ItemId, Mail, MailId, Recurrence, Reminder, Replaces, Step, Store,
    store::SearchKind,
};

fn titles(world: &World, range: Interval) -> Vec<String> {
    let found = world.store.occurrences(range, &tz()).unwrap();
    found
        .iter()
        .map(|o| {
            format!(
                "{} {}",
                local(o.time.interval(&tz()).unwrap().start),
                o.event.title
            )
        })
        .collect()
}

fn mail() -> Mail {
    Mail {
        id: MailId::for_message("<1@example.com>"),
        message_id: "<1@example.com>".into(),
        from_name: "Anna Kovács".into(),
        from_address: "anna@example.com".into(),
        subject: "Lease renewal".into(),
        body: "Could you send me the signed copy by Wednesday?".into(),
        received_at: ts("2026-12-28T08:52"),
    }
}

#[test]
fn keeps_everything_after_reopening() {
    let path = std::env::temp_dir().join(format!("seiton-test-{}.db", MailId::new()));
    let mut world = World::new();
    world.store = Store::open(&path, Timestamp::now).unwrap();
    world.store.save_list(&world.list).unwrap();
    world.store.save_calendar(&world.calendar).unwrap();
    let mail = mail();
    world.store.save_mail(&mail).unwrap();

    let mut task = world.new_task("Send signed lease");
    task.notes = "Two copies".into();
    task.due = Some(date(2026, 12, 30));
    task.planned_at = Some(ts("2026-12-28T12:00"));
    task.minutes = Some(25);
    task.steps = vec![Step::new("Print"), Step::new("Sign")];
    task.steps[0].done = true;
    task.repeat = Some(Recurrence::new("FREQ=YEARLY").unwrap());
    task.reminders = vec![Reminder { minutes_before: 5 }];
    task.mail_id = Some(mail.id);
    world.store.save_task(&task).unwrap();

    let mut event = world.new_event("Dentist", "2026-12-28T14:30", 45);
    event.location = "Main street 1".into();
    let mut repeat = Recurrence::new("FREQ=MONTHLY").unwrap();
    repeat.except.push("2027-01-28T14:30".parse().unwrap());
    event.repeat = Some(repeat);
    world.store.save_event(&event).unwrap();
    let mut settings = world.store.settings().unwrap();
    settings.task_minutes = 45;
    world.store.save_settings(&settings).unwrap();

    drop(world.store);
    let store = Store::open(&path, Timestamp::now).unwrap();
    assert_eq!(store.task(task.id).unwrap(), Some(task));
    assert_eq!(store.event(event.id).unwrap(), Some(event));
    assert_eq!(store.mail(mail.id).unwrap(), Some(mail));
    assert_eq!(store.settings().unwrap(), settings);
    assert_eq!(store.lists().unwrap(), [world.list]);
    assert_eq!(store.calendars().unwrap(), [world.calendar]);
    drop(store);
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
}

#[test]
fn saving_again_updates() {
    let mut world = World::new();
    let mut task = world.new_task("Groceries");
    task.steps = vec![Step::new("Check the fridge"), Step::new("Go")];
    world.store.save_task(&task).unwrap();
    task.title = "Shopping".into();
    task.steps.remove(0);
    world.store.save_task(&task).unwrap();
    assert_eq!(world.store.open_tasks().unwrap(), [task]);
}

#[test]
fn open_tasks_start_with_those_that_need_a_time() {
    let mut world = World::new();
    world.task("Planned", "2026-12-28T12:00", 30);
    let someday = world.new_task("Someday");
    let mut soon = world.new_task("Soon");
    soon.due = Some(date(2026, 12, 30));
    world.store.save_task(&someday).unwrap();
    world.store.save_task(&soon).unwrap();
    let open = world.store.open_tasks().unwrap();
    let order: Vec<_> = open.iter().map(|t| &*t.title).collect();
    assert_eq!(order, ["Soon", "Someday", "Planned"]);
}

#[test]
fn completing_and_reopening() {
    let mut world = World::new();
    let task = world.task("Gym", "2026-12-28T08:15", 45);
    let now = ts("2026-12-28T09:00");
    assert_eq!(
        world.store.complete_task(task.id, now, &tz()).unwrap(),
        None
    );
    assert!(world.store.open_tasks().unwrap().is_empty());
    assert_eq!(world.store.done_tasks(now).unwrap().len(), 1);
    world.store.reopen_task(task.id).unwrap();
    assert_eq!(world.store.open_tasks().unwrap(), [task]);
}

#[test]
fn completing_a_repeating_task_adds_the_next_one() {
    let mut world = World::new();
    let mut task = world.task("Gym", "2026-12-21T08:15", 45);
    task.repeat = Some(Recurrence::new("FREQ=WEEKLY;COUNT=4").unwrap());
    task.due = Some(date(2026, 12, 22));
    task.steps = vec![Step::new("Pack")];
    task.steps[0].done = true;
    world.store.save_task(&task).unwrap();

    // Done a week late: the 28th is past as well, so skip to 4 January.
    let now = ts("2026-12-28T09:00");
    let next = world
        .store
        .complete_task(task.id, now, &tz())
        .unwrap()
        .unwrap();
    assert_eq!(next.planned_at, Some(ts("2027-01-04T08:15")));
    assert_eq!(next.due, Some(date(2027, 1, 5)));
    assert_eq!(next.repeat.as_ref().unwrap().rule(), "FREQ=WEEKLY;COUNT=2");
    assert!(!next.steps[0].done);
    assert_eq!(world.store.open_tasks().unwrap(), [next]);

    // Doing it again adds nothing, even after reopening it.
    assert_eq!(
        world.store.complete_task(task.id, now, &tz()).unwrap(),
        None
    );
    world.store.reopen_task(task.id).unwrap();
    assert_eq!(
        world.store.complete_task(task.id, now, &tz()).unwrap(),
        None
    );
    assert_eq!(world.store.open_tasks().unwrap().len(), 1);
}

#[test]
fn a_repeating_task_without_a_time_may_be_due_today() {
    let mut world = World::new();
    let mut task = world.new_task("Water plants");
    task.due = Some(date(2026, 12, 27));
    task.repeat = Some(Recurrence::new("FREQ=DAILY").unwrap());
    world.store.save_task(&task).unwrap();
    let now = ts("2026-12-28T09:00");
    let next = world
        .store
        .complete_task(task.id, now, &tz())
        .unwrap()
        .unwrap();
    assert_eq!(next.due, Some(date(2026, 12, 28)));
}

#[test]
fn repeating_events_keep_their_local_time() {
    let mut world = World::new();
    let mut event = world.new_event("Class", "2026-03-23T09:00", 60);
    event.repeat = Some(Recurrence::new("FREQ=WEEKLY").unwrap());
    world.store.save_event(&event).unwrap();
    // The clocks change on 29 March.
    let found = titles(&world, range("2026-03-23T00:00", "2026-04-06T00:00"));
    assert_eq!(found, ["Mon 09:00 Class", "Mon 09:00 Class"]);
}

#[test]
fn a_time_skipped_by_a_clock_change_moves_forward() {
    let mut world = World::new();
    let mut event = world.new_event("Night", "2026-03-28T02:30", 30);
    event.repeat = Some(Recurrence::new("FREQ=DAILY").unwrap());
    world.store.save_event(&event).unwrap();
    let found = titles(&world, range("2026-03-28T00:00", "2026-03-31T00:00"));
    assert_eq!(
        found,
        ["Sat 02:30 Night", "Sun 03:30 Night", "Mon 02:30 Night"]
    );
}

#[test]
fn events_keep_their_own_time_zone() {
    let mut world = World::new();
    let start = "2026-12-28T09:00[America/New_York]".parse().unwrap();
    let time = EventTime::Timed { start, minutes: 30 };
    let event = Event::new(world.calendar.id, "Call", time);
    world.store.save_event(&event).unwrap();
    let day = range("2026-12-28T00:00", "2026-12-29T00:00");
    assert_eq!(titles(&world, day), ["Mon 15:00 Call"]);
    assert_eq!(world.store.event(event.id).unwrap(), Some(event));
}

#[test]
fn all_day_events_cover_the_users_day() {
    let mut world = World::new();
    let time = EventTime::AllDay {
        start: date(2027, 1, 1),
        days: 2,
    };
    let event = Event::new(world.calendar.id, "Holiday", time);
    world.store.save_event(&event).unwrap();
    for zone in ["Pacific/Kiritimati", "Pacific/Pago_Pago", "Europe/Budapest"] {
        let tz = TimeZone::get(zone).unwrap();
        let count = |day: i8| {
            let day = date(2027, 1, day);
            let midnight =
                |d: jiff::civil::Date| d.to_zoned_datetime(tz.clone()).unwrap().timestamp();
            let range = Interval {
                start: midnight(day),
                end: midnight(day.tomorrow().unwrap()),
            };
            world.store.occurrences(range, &tz).unwrap().len()
        };
        assert_eq!([count(1), count(2), count(3)], [1, 1, 0], "{zone}");
    }
    // And they leave the day free for planning.
    assert_eq!(
        world
            .store
            .free_time(date(2027, 1, 1), &tz())
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn an_event_from_yesterday_that_is_still_going_is_found() {
    let mut world = World::new();
    let mut event = world.new_event("Night shift", "2026-12-01T22:00", 480);
    event.repeat = Some(Recurrence::new("FREQ=DAILY").unwrap());
    world.store.save_event(&event).unwrap();
    let found = titles(&world, range("2026-12-28T05:00", "2026-12-28T07:00"));
    assert_eq!(found, ["Sun 22:00 Night shift"]);
}

#[test]
fn moving_and_cancelling_one_occurrence() {
    let mut world = World::new();
    let mut class = world.new_event("Class", "2026-12-28T09:00", 60);
    class.repeat = Some(Recurrence::new("FREQ=DAILY;COUNT=4").unwrap());
    world.store.save_event(&class).unwrap();
    let week = range("2026-12-28T00:00", "2027-01-04T00:00");

    let mut moved = world.new_event("Class", "2026-12-29T15:00", 60);
    moved.replaces = Some(Replaces {
        series: class.id,
        original_start: "2026-12-29T09:00".parse().unwrap(),
    });
    world.store.save_event(&moved).unwrap();
    assert_eq!(
        titles(&world, week),
        [
            "Mon 09:00 Class",
            "Tue 15:00 Class",
            "Wed 09:00 Class",
            "Thu 09:00 Class"
        ]
    );

    // Cancel the moved one and a plain one.
    let found = world.store.occurrences(week, &tz()).unwrap();
    world.store.cancel_occurrence(&found[1]).unwrap();
    world.store.cancel_occurrence(&found[2]).unwrap();
    assert_eq!(titles(&world, week), ["Mon 09:00 Class", "Thu 09:00 Class"]);

    world.store.delete_event(class.id).unwrap();
    assert!(titles(&world, week).is_empty());
}

#[test]
fn cancelling_a_single_event_deletes_it() {
    let mut world = World::design_week();
    let day = range("2026-12-28T00:00", "2026-12-29T00:00");
    let found = world.store.occurrences(day, &tz()).unwrap();
    world.store.cancel_occurrence(&found[0]).unwrap();
    assert_eq!(titles(&world, day), ["Mon 14:30 Dentist"]);
}

#[test]
fn search_finds_words_by_their_start() {
    let mut world = World::design_week();
    let mut task = world.new_task("Reply about the rent");
    task.steps = vec![Step::new("Find the lease")];
    world.store.save_task(&task).unwrap();
    let mail = mail();
    world.store.save_mail(&mail).unwrap();
    let find = |kind, text: &str| -> Vec<String> {
        let hits = world.store.search(kind, text, 10).unwrap();
        hits.into_iter().map(|hit| hit.title).collect()
    };

    // A match in the title comes before one in a step.
    assert_eq!(
        find(SearchKind::Task, "leas"),
        ["Sign the lease", "Reply about the rent"]
    );
    assert_eq!(find(SearchKind::Event, "mark"), ["Lunch with Márk"]);
    assert_eq!(
        find(SearchKind::Mail, "KOVÁCS wednesday"),
        ["Lease renewal"]
    );
    assert_eq!(
        find(SearchKind::Mail, "anna@example.com"),
        ["Lease renewal"]
    );
    assert!(find(SearchKind::Task, "lease dentist").is_empty());
    for odd in ["", "  ", "\"", "a OR", "NEAR(", "*", "title:", "'; --"] {
        find(SearchKind::Task, odd);
    }
    let hit = &world.store.search(SearchKind::Mail, "lease", 10).unwrap()[0];
    assert_eq!(hit.item, ItemId::Mail(mail.id));
}

#[test]
fn search_follows_changes_and_deletes() {
    let mut world = World::design_week();
    let mut task = world.task("Old name", "2026-12-28T18:00", 30);
    task.title = "New name".into();
    world.store.save_task(&task).unwrap();
    let count = |world: &World, text| {
        let kinds = [SearchKind::Task, SearchKind::Event];
        kinds.map(|kind| world.store.search(kind, text, 10).unwrap().len())
    };
    assert_eq!(count(&world, "old"), [0, 0]);
    assert_eq!(count(&world, "new"), [1, 0]);
    assert_eq!(count(&world, "dentist"), [0, 1]);
    world.store.delete_calendar(world.calendar.id).unwrap();
    world.store.delete_list(world.list.id).unwrap();
    assert_eq!(count(&world, "new"), [0, 0]);
    assert_eq!(count(&world, "dentist"), [0, 0]);
}

#[test]
fn deleting_mail_keeps_the_task_made_from_it() {
    let mut world = World::new();
    let mail = mail();
    world.store.save_mail(&mail).unwrap();
    let mut task = world.new_task("Send signed lease");
    task.mail_id = Some(mail.id);
    world.store.save_task(&task).unwrap();
    world.store.delete_mail(mail.id).unwrap();
    assert_eq!(world.store.task(task.id).unwrap().unwrap().mail_id, None);
}

#[test]
fn occurrences_know_their_exact_time() {
    let world = World::design_week();
    let day = range("2026-12-28T00:00", "2026-12-29T00:00");
    let found = world.store.occurrences(day, &tz()).unwrap();
    assert_eq!(found[0].original_start(), at("2026-12-28T13:00").datetime());
}

#[test]
fn a_task_can_take_the_whole_day() {
    let mut world = World::new();
    let mut task = world.new_task("Clean up");
    task.planned_day = Some(date(2026, 12, 28));
    task.due = Some(date(2026, 12, 30));
    task.repeat = Some(Recurrence::new("FREQ=WEEKLY").unwrap());
    task.reminders = vec![Reminder { minutes_before: 0 }];
    world.store.save_task(&task).unwrap();

    let days = |from: &str, to: &str| Interval {
        start: ts(from),
        end: ts(to),
    };
    let on = |store: &Store, day: Interval| store.planned_tasks(day, &tz()).unwrap().len();
    assert_eq!(
        on(&world.store, days("2026-12-27T00:00", "2026-12-28T00:00")),
        0
    );
    assert_eq!(
        on(&world.store, days("2026-12-28T00:00", "2026-12-29T00:00")),
        1
    );
    assert_eq!(
        on(&world.store, days("2026-12-29T00:00", "2026-12-30T00:00")),
        0
    );

    // It leaves the day free for other things, and starts at midnight.
    let free = world.store.free_time(date(2026, 12, 28), &tz()).unwrap();
    assert_eq!(free.len(), 1);
    let midnight = days("2026-12-28T00:00", "2026-12-28T00:01");
    let reminders = world.store.reminders(midnight, &tz()).unwrap();
    assert!(reminders[0].all_day);

    let next = world
        .store
        .complete_task(task.id, ts("2026-12-28T09:00"), &tz())
        .unwrap()
        .unwrap();
    assert_eq!(next.planned_day, Some(date(2027, 1, 4)));
    assert_eq!(next.planned_at, None);
    assert_eq!(next.due, Some(date(2027, 1, 6)));

    // An exact time takes the place of the day.
    let mut timed = next.clone();
    timed.planned_at = Some(ts("2027-01-04T10:00"));
    let stored = world.store.update_task(&next, &timed).unwrap();
    assert_eq!(stored.planned_day, None);
    assert_eq!(stored.planned_at, timed.planned_at);
}

#[test]
fn undoing_a_repeating_task_leaves_nothing_behind() {
    let mut world = World::new();
    let mut task = world.task("Gym", "2026-12-28T08:15", 45);
    let mut repeat = Recurrence::new("FREQ=WEEKLY;COUNT=4").unwrap();
    repeat.except.push("2027-01-11T08:15:00".parse().unwrap());
    task.repeat = Some(repeat);
    task.steps = vec![Step::new("Pack")];
    world.store.save_task(&task).unwrap();

    // Not a whole second, which is all that is stored.
    let now = ts("2026-12-28T09:00") + jiff::SignedDuration::from_millis(1);
    let store = &mut world.store;
    // The second time shows that the first left nothing behind.
    for _ in 0..2 {
        let next = store.complete_task(task.id, now, &tz()).unwrap().unwrap();
        assert!(store.undo_complete(&task, &next).unwrap());
        assert_eq!(store.open_tasks().unwrap(), [task.clone()]);
    }

    // What was done to the next one since then isn't lost.
    let next = store.complete_task(task.id, now, &tz()).unwrap().unwrap();
    let mut edited = next.clone();
    edited.notes = "Bring a towel".into();
    store.save_task(&edited).unwrap();
    assert!(!store.undo_complete(&task, &next).unwrap());
    let reopened = store.task(task.id).unwrap().unwrap();
    assert!(!reopened.is_done() && reopened.repeat.is_none());
    assert_eq!(store.task(next.id).unwrap(), Some(edited));
}

#[test]
fn the_next_occurrence_is_the_one_to_show() {
    let mut world = World::new();
    let mut event = world.new_event("Class", "2026-09-07T09:00", 60);
    event.repeat = Some(Recurrence::new("FREQ=WEEKLY;UNTIL=20270118").unwrap());
    world.store.save_event(&event).unwrap();
    let next = |world: &World, id, now: &str| {
        let found = world.store.next_occurrence(id, ts(now), &tz()).unwrap();
        found.map(|o| {
            tz().to_datetime(o.time.interval(&tz()).unwrap().start)
                .to_string()
        })
    };
    let is = |start: &str| Some(format!("{start}:00"));
    assert_eq!(
        next(&world, event.id, "2026-01-01T00:00"),
        is("2026-09-07T09:00")
    );
    assert_eq!(
        next(&world, event.id, "2026-12-28T09:59"),
        is("2026-12-28T09:00")
    );
    assert_eq!(
        next(&world, event.id, "2026-12-28T10:00"),
        is("2027-01-04T09:00")
    );
    // The last one, once all are over.
    assert_eq!(
        next(&world, event.id, "2027-06-01T00:00"),
        is("2027-01-18T09:00")
    );

    // Cancelling what was found is not about the first one.
    let found = world
        .store
        .next_occurrence(event.id, ts("2026-12-28T10:00"), &tz());
    world
        .store
        .cancel_occurrence(&found.unwrap().unwrap())
        .unwrap();
    assert_eq!(
        next(&world, event.id, "2026-12-28T10:00"),
        is("2027-01-11T09:00")
    );
    assert_eq!(
        next(&world, event.id, "2026-01-01T00:00"),
        is("2026-09-07T09:00")
    );

    // A moved one is an event of its own.
    let mut moved = world.new_event("Class", "2027-01-12T14:00", 60);
    moved.replaces = Some(Replaces {
        series: event.id,
        original_start: "2027-01-11T09:00:00".parse().unwrap(),
    });
    moved.id = world.store.save_event(&moved).unwrap();
    assert_eq!(
        next(&world, event.id, "2026-12-28T10:00"),
        is("2027-01-18T09:00")
    );
    assert_eq!(
        next(&world, moved.id, "2026-12-28T10:00"),
        is("2027-01-12T14:00")
    );
    world.store.delete_event(event.id).unwrap();
    assert_eq!(next(&world, event.id, "2026-12-28T10:00"), None);
}

#[test]
fn a_deleted_list_or_calendar_can_be_restored() {
    let mut world = World::design_week();
    let mut done = world.task("Laundry", "2026-12-27T10:00", 30);
    done.steps = vec![Step::new("Whites")];
    done.completed_at = Some(ts("2026-12-27T11:00"));
    world.store.save_task(&done).unwrap();
    let mut series = world.new_event("Class", "2026-12-28T09:00", 60);
    series.repeat = Some(Recurrence::new("FREQ=DAILY;COUNT=3").unwrap());
    world.store.save_event(&series).unwrap();
    // Its series is about to go, although it is in another calendar itself.
    let other = seiton_core::Calendar::new("Other", "#000000");
    world.store.save_calendar(&other).unwrap();
    let mut moved = world.new_event("Class", "2026-12-29T18:00", 60);
    moved.calendar_id = other.id;
    moved.replaces = Some(Replaces {
        series: series.id,
        original_start: "2026-12-29T09:00:00".parse().unwrap(),
    });
    world.store.save_event(&moved).unwrap();

    let week = range("2026-12-27T00:00", "2027-01-03T00:00");
    let everything = |store: &Store| {
        (
            store.lists().unwrap(),
            store.calendars().unwrap(),
            store.planned_tasks(week, &tz()).unwrap(),
            store.occurrences(week, &tz()).unwrap(),
        )
    };
    let before = everything(&world.store);
    let list = world.store.delete_list(world.list.id).unwrap().unwrap();
    let calendar = world
        .store
        .delete_calendar(world.calendar.id)
        .unwrap()
        .unwrap();
    let (_, _, tasks, events) = everything(&world.store);
    assert!(tasks.is_empty() && events.is_empty());
    assert_eq!(world.store.delete_list(world.list.id).unwrap(), None);

    world.store.restore_list(&list).unwrap();
    world.store.restore_calendar(&calendar).unwrap();
    assert_eq!(everything(&world.store), before);
}

#[test]
fn a_backup_opens_as_another_device() {
    let path = std::env::temp_dir().join(format!("seiton-test-{}.db", MailId::new()));
    let mut world = World::design_week();
    let mut settings = world.store.settings().unwrap();
    settings.task_minutes = 45;
    world.store.save_settings(&settings).unwrap();
    world.store.back_up(&path).unwrap();
    // Never over something else.
    assert!(world.store.back_up(&path).is_err());

    let restored = Store::open(&path, || ts("2026-12-30T12:00")).unwrap();
    assert_eq!(
        restored.open_tasks().unwrap(),
        world.store.open_tasks().unwrap()
    );
    assert_eq!(restored.settings().unwrap(), settings);
    assert_ne!(
        restored.device_id().unwrap(),
        world.store.device_id().unwrap()
    );
    // Opening it is no change that another device would have to take over.
    let seen = world.store.seen().unwrap();
    assert!(restored.changes_since(&seen).unwrap().fields.is_empty());
    let id = restored.device_id().unwrap();
    drop(restored);
    let again = Store::open(&path, Timestamp::now).unwrap();
    assert_eq!(again.device_id().unwrap(), id);
    drop(again);
    std::fs::remove_file(path).unwrap();
}
