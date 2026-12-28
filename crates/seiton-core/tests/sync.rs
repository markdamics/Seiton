mod common;

use std::sync::{
    Arc,
    atomic::{AtomicI64, Ordering},
};

use common::{range, ts, tz};
use jiff::{SignedDuration, Timestamp, civil::DateTime};
use seiton_core::{
    Calendar, Delta, Error, Event, EventId, EventTime, ItemKind, Mail, MailId, Recurrence,
    Reminder, Replaces, SearchKind, Seen, Step, Store, Task, TaskList,
};

/// One device. `clock` is how far its time is from the start of the test.
struct Device {
    store: Store,
    clock: Arc<AtomicI64>,
}

impl Device {
    fn new() -> Self {
        let clock = Arc::new(AtomicI64::new(0));
        let seconds = Arc::clone(&clock);
        let now = move || {
            ts("2026-12-28T08:00") + SignedDuration::from_secs(seconds.load(Ordering::Relaxed))
        };
        Self {
            store: Store::open_in_memory(now).unwrap(),
            clock,
        }
    }

    fn at(&mut self, seconds: i64) -> &mut Store {
        self.clock.store(seconds, Ordering::Relaxed);
        &mut self.store
    }

    /// Takes in what `other` knows, by way of JSON as over the network.
    fn pull(&mut self, other: &Device) -> Vec<ItemKind> {
        let delta = other
            .store
            .changes_since(&self.store.seen().unwrap())
            .unwrap();
        let json = serde_json::to_string(&delta).unwrap();
        let delta: Delta = serde_json::from_str(&json).unwrap();
        self.store.merge(&delta).unwrap().into_iter().collect()
    }

    /// Everything a user could see.
    fn everything(&self) -> String {
        let store = &self.store;
        let year = range("2026-06-01T00:00", "2027-06-01T00:00");
        let mut done = store.done_tasks(Timestamp::UNIX_EPOCH).unwrap();
        done.sort_by_key(|task| task.id);
        let mut occurrences = store.occurrences(year, &tz()).unwrap();
        occurrences.sort_by_key(|o| (o.original_start(), o.event.id));
        let mut found = Vec::new();
        for kind in [SearchKind::Task, SearchKind::Event, SearchKind::Mail] {
            let mut hits = store.search(kind, "a", 1000).unwrap();
            hits.sort_by_key(|hit| format!("{hit:?}"));
            found.push(hits);
        }
        format!(
            "{:#?}",
            (
                store.settings().unwrap(),
                store.lists().unwrap(),
                store.calendars().unwrap(),
                store.open_tasks().unwrap(),
                done,
                occurrences,
                found,
            )
        )
    }
}

/// Shows only where the first difference is, because everything is a lot.
#[track_caller]
fn assert_same(a: &Device, b: &Device, when: &str) {
    let (a, b) = (a.everything(), b.everything());
    if a != b {
        let same = a.lines().zip(b.lines()).take_while(|(a, b)| a == b).count();
        let near = |text: &str| -> Vec<String> {
            let lines = text.lines().skip(same.saturating_sub(15)).take(40);
            lines.map(str::to_owned).collect()
        };
        panic!("{when}: {:#?} is not {:#?}", near(&a), near(&b));
    }
}

fn sync(a: &mut Device, b: &mut Device) {
    a.pull(b);
    b.pull(a);
    a.pull(b);
    assert_same(a, b, "after syncing");
    // Nothing is left to say.
    let delta = a.store.changes_since(&b.store.seen().unwrap()).unwrap();
    assert!(delta.fields.is_empty(), "{delta:#?}");
}

/// A laptop and a phone with the same list, calendar and task.
struct Pair {
    laptop: Device,
    phone: Device,
    list: TaskList,
    calendar: Calendar,
    task: Task,
}

impl Pair {
    fn new() -> Self {
        let mut laptop = Device::new();
        let list = TaskList::new("Home");
        let calendar = Calendar::new("Personal", "#8f4430");
        let mut task = Task::new(list.id, "Call the bank", ts("2026-12-27T12:00"));
        task.steps = vec![Step::new("Find the number"), Step::new("Call")];
        laptop.store.save_list(&list).unwrap();
        laptop.store.save_calendar(&calendar).unwrap();
        laptop.store.save_task(&task).unwrap();
        let mut phone = Device::new();
        sync(&mut laptop, &mut phone);
        Self {
            laptop,
            phone,
            list,
            calendar,
            task,
        }
    }

    fn sync(&mut self) {
        sync(&mut self.laptop, &mut self.phone);
    }

    fn class(&mut self) -> Event {
        let time = EventTime::Timed {
            start: common::at("2026-12-28T09:00"),
            minutes: 60,
        };
        let mut class = Event::new(self.calendar.id, "Class", time);
        class.repeat = Some(Recurrence::new("FREQ=DAILY;COUNT=5").unwrap());
        self.laptop.store.save_event(&class).unwrap();
        self.sync();
        class
    }
}

fn moved(class: &Event, original_start: &str, to: &str) -> Event {
    let time = EventTime::Timed {
        start: common::at(to),
        minutes: 60,
    };
    let mut event = Event::new(class.calendar_id, "Class", time);
    event.replaces = Some(Replaces {
        series: class.id,
        original_start: original_start.parse().unwrap(),
    });
    event
}

fn starts(device: &Device) -> Vec<String> {
    let week = range("2026-12-28T00:00", "2027-01-04T00:00");
    let found = device.store.occurrences(week, &tz()).unwrap();
    found
        .iter()
        .map(|o| o.time.local_start().strftime("%a %H:%M").to_string())
        .collect()
}

#[test]
fn a_new_device_gets_everything() {
    let mut pair = Pair::new();
    pair.class();
    let mail = Mail {
        id: MailId::for_message("<1@example.com>"),
        message_id: "<1@example.com>".into(),
        from_name: "Anna".into(),
        from_address: "anna@example.com".into(),
        subject: "Lease".into(),
        body: "See attached".into(),
        received_at: ts("2026-12-28T07:00"),
    };
    pair.laptop.store.save_mail(&mail).unwrap();
    pair.task.mail_id = Some(mail.id);
    pair.task.due = Some("2026-12-30".parse().unwrap());
    pair.task.planned_at = Some(ts("2026-12-29T10:00"));
    pair.task.reminders = vec![Reminder { minutes_before: 5 }];
    pair.laptop.store.save_task(&pair.task).unwrap();

    // The laptop is gone, and its replacement gets everything from the phone.
    pair.sync();
    let before = pair.laptop.everything();
    let mut replacement = Device::new();
    sync(&mut replacement, &mut pair.phone);
    assert_eq!(replacement.everything(), before);
    assert_eq!(replacement.store.mail(mail.id).unwrap(), Some(mail));
    assert_eq!(
        replacement.store.task(pair.task.id).unwrap(),
        Some(pair.task)
    );
    let hits = replacement
        .store
        .search(SearchKind::Task, "number", 9)
        .unwrap();
    assert_eq!(hits.len(), 1, "steps are findable");
}

#[test]
fn changes_to_different_fields_are_both_kept() {
    let mut pair = Pair::new();
    let mut renamed = pair.task.clone();
    renamed.title = "Call the new bank".into();
    pair.laptop.at(10).save_task(&renamed).unwrap();
    let now = ts("2026-12-28T09:00");
    pair.phone
        .at(5)
        .complete_task(pair.task.id, now, &tz())
        .unwrap();
    pair.sync();
    let task = pair.phone.store.task(pair.task.id).unwrap().unwrap();
    assert_eq!(task.title, "Call the new bank");
    assert_eq!(task.completed_at, Some(now));
}

#[test]
fn the_later_change_to_a_field_wins() {
    let mut pair = Pair::new();
    let mut task = pair.task.clone();
    task.title = "Later".into();
    pair.phone.at(20).save_task(&task).unwrap();
    task.title = "Earlier".into();
    pair.laptop.at(10).save_task(&task).unwrap();
    pair.sync();
    let title = |device: &Device| device.store.task(task.id).unwrap().unwrap().title;
    assert_eq!(title(&pair.laptop), "Later");

    // A change made after seeing another one wins, even if the clock is behind.
    task.title = "Latest".into();
    pair.laptop.at(-1000).save_task(&task).unwrap();
    pair.sync();
    assert_eq!(title(&pair.phone), "Latest");
}

#[test]
fn saving_without_a_change_sends_nothing() {
    let mut pair = Pair::new();
    let mut task = pair.task.clone();
    // Only whole seconds are stored.
    task.created_at += SignedDuration::from_millis(300);
    pair.laptop.at(10).save_task(&task).unwrap();
    pair.laptop.at(11).save_list(&pair.list).unwrap();
    let settings = pair.laptop.store.settings().unwrap();
    pair.laptop.at(12).save_settings(&settings).unwrap();
    assert!(pair.phone.pull(&pair.laptop).is_empty());
}

#[test]
fn merging_tells_what_changed() {
    let mut pair = Pair::new();
    pair.task.steps[1].done = true;
    pair.laptop.store.save_task(&pair.task).unwrap();
    assert_eq!(pair.phone.pull(&pair.laptop), [ItemKind::Task]);
}

#[test]
fn steps_are_merged_one_by_one() {
    let mut pair = Pair::new();
    let mut on_laptop = pair.task.clone();
    on_laptop.steps[0].done = true;
    on_laptop.steps.push(Step::new("Write it down"));
    let mut on_phone = pair.task.clone();
    on_phone.steps[1].done = true;
    on_phone.steps.push(Step::new("Tell Anna"));
    pair.laptop.at(1).save_task(&on_laptop).unwrap();
    pair.phone.at(2).save_task(&on_phone).unwrap();
    pair.sync();
    let steps = pair.laptop.store.task(pair.task.id).unwrap().unwrap().steps;
    assert_eq!(steps.len(), 4);
    assert!(steps[0].done && steps[1].done);

    let mut fewer = pair.laptop.store.task(pair.task.id).unwrap().unwrap();
    fewer.steps.remove(0);
    pair.laptop.at(3).save_task(&fewer).unwrap();
    pair.sync();
    let steps = &pair.phone.store.open_tasks().unwrap()[0].steps;
    assert_eq!(steps.len(), 3);
}

#[test]
fn deleted_items_stay_deleted() {
    let mut pair = Pair::new();
    pair.laptop.at(1).delete_task(pair.task.id).unwrap();
    let mut task = pair.task.clone();
    task.notes = "Changed later, without knowing".into();
    pair.phone.at(9).save_task(&task).unwrap();
    pair.sync();
    assert_eq!(pair.laptop.store.task(task.id).unwrap(), None);
    let hits = pair
        .phone
        .store
        .search(SearchKind::Task, "bank", 9)
        .unwrap();
    assert!(hits.is_empty());

    // Saving it again on purpose, as for undo, brings it back everywhere.
    pair.phone.at(10).save_task(&pair.task).unwrap();
    pair.sync();
    assert_eq!(
        pair.laptop.store.task(task.id).unwrap(),
        Some(pair.task.clone())
    );
}

#[test]
fn a_deleted_list_returns_with_a_new_task() {
    let mut pair = Pair::new();
    let new = Task::new(pair.list.id, "New", ts("2026-12-28T08:00"));
    pair.phone.at(1).save_task(&new).unwrap();
    pair.laptop.at(2).delete_list(pair.list.id).unwrap();
    pair.sync();
    let laptop = &mut pair.laptop;
    assert_eq!(laptop.store.lists().unwrap(), [pair.list.clone()]);
    assert_eq!(laptop.store.open_tasks().unwrap(), [new]);

    // Without anything new, it is just gone.
    laptop.at(3).delete_list(pair.list.id).unwrap();
    pair.sync();
    assert!(pair.phone.store.lists().unwrap().is_empty());
}

#[test]
fn a_task_moved_out_of_a_deleted_list_keeps_its_steps() {
    let mut pair = Pair::new();
    let other = TaskList::new("Work");
    pair.laptop.at(1).save_list(&other).unwrap();
    pair.task.list_id = other.id;
    pair.laptop.at(2).save_task(&pair.task).unwrap();
    pair.laptop.at(3).delete_list(pair.list.id).unwrap();
    pair.sync();
    assert_eq!(pair.phone.store.open_tasks().unwrap(), [pair.task]);
}

#[test]
fn finishing_a_repeating_task_twice_gives_one_next_task() {
    let mut pair = Pair::new();
    pair.task.planned_at = Some(ts("2026-12-28T08:15"));
    pair.task.repeat = Some(Recurrence::new("FREQ=WEEKLY").unwrap());
    pair.laptop.store.save_task(&pair.task).unwrap();
    pair.sync();
    let id = pair.task.id;
    pair.laptop
        .at(1)
        .complete_task(id, ts("2026-12-28T09:00"), &tz())
        .unwrap();
    pair.phone
        .at(2)
        .complete_task(id, ts("2026-12-28T09:01"), &tz())
        .unwrap();
    pair.sync();
    let open = pair.phone.store.open_tasks().unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].steps.len(), 2);

    // Making the finished one repeat again doesn't touch the next one.
    pair.laptop.store.reopen_task(id).unwrap();
    pair.laptop.store.save_task(&pair.task).unwrap();
    let another = pair
        .laptop
        .store
        .complete_task(id, ts("2026-12-28T10:00"), &tz())
        .unwrap()
        .unwrap();
    assert_ne!(another.id, open[0].id);
    pair.sync();
}

#[test]
fn moving_an_occurrence_twice_keeps_the_later_time() {
    let mut pair = Pair::new();
    let class = pair.class();
    let original = "2026-12-29T09:00";
    let a = pair
        .laptop
        .at(1)
        .save_event(&moved(&class, original, "2026-12-29T14:00"))
        .unwrap();
    let b = pair
        .phone
        .at(2)
        .save_event(&moved(&class, original, "2026-12-29T17:00"))
        .unwrap();
    assert_eq!(a, b);
    pair.sync();
    assert_eq!(
        starts(&pair.laptop),
        [
            "Mon 09:00",
            "Tue 17:00",
            "Wed 09:00",
            "Thu 09:00",
            "Fri 09:00"
        ]
    );
}

#[test]
fn cancelling_different_occurrences_keeps_both() {
    let mut pair = Pair::new();
    pair.class();
    let week = range("2026-12-28T00:00", "2027-01-04T00:00");
    let found = pair.laptop.store.occurrences(week, &tz()).unwrap();
    pair.laptop.at(1).cancel_occurrence(&found[1]).unwrap();
    pair.phone.at(2).cancel_occurrence(&found[3]).unwrap();
    pair.sync();
    assert_eq!(
        starts(&pair.laptop),
        ["Mon 09:00", "Wed 09:00", "Fri 09:00"]
    );

    // And one can be put back.
    let mut class = pair.phone.store.event(found[0].event.id).unwrap().unwrap();
    let except = &mut class.repeat.as_mut().unwrap().except;
    except.retain(|start| *start != "2026-12-29T09:00".parse::<DateTime>().unwrap());
    pair.phone.at(3).save_event(&class).unwrap();
    pair.sync();
    assert_eq!(starts(&pair.laptop).len(), 4);
}

#[test]
fn deleting_a_series_includes_what_was_moved_elsewhere() {
    let mut pair = Pair::new();
    let class = pair.class();
    let moved = moved(&class, "2026-12-29T09:00", "2026-12-29T14:00");
    pair.phone.at(9).save_event(&moved).unwrap();
    pair.laptop.at(1).delete_event(class.id).unwrap();
    pair.sync();
    assert!(starts(&pair.laptop).is_empty());
}

#[test]
fn deleted_mail_leaves_new_tasks_alone() {
    let mut pair = Pair::new();
    let mail = Mail {
        id: MailId::for_message("<2@example.com>"),
        message_id: "<2@example.com>".into(),
        from_name: String::new(),
        from_address: String::new(),
        subject: "Lease".into(),
        body: String::new(),
        received_at: ts("2026-12-28T07:00"),
    };
    pair.laptop.store.save_mail(&mail).unwrap();
    pair.sync();
    pair.laptop.at(1).delete_mail(mail.id).unwrap();
    pair.task.mail_id = Some(mail.id);
    pair.phone.at(2).save_task(&pair.task).unwrap();
    pair.sync();
    let task = pair.laptop.store.task(pair.task.id).unwrap().unwrap();
    assert_eq!(task.mail_id, None);
}

#[test]
fn defaults_of_a_new_device_dont_replace_settings() {
    let mut laptop = Device::new();
    let mut settings = laptop.store.settings().unwrap();
    settings.task_minutes = 45;
    laptop.at(1).save_settings(&settings).unwrap();
    let mut phone = Device::new();
    let mut on_phone = phone.store.settings().unwrap();
    on_phone.event_minutes = 90;
    phone.at(100).save_settings(&on_phone).unwrap();
    sync(&mut laptop, &mut phone);
    settings.event_minutes = 90;
    assert_eq!(phone.store.settings().unwrap(), settings);
}

#[test]
fn refuses_changes_it_cant_place() {
    let mut pair = Pair::new();
    let mut other = Device::new();
    let gap = pair
        .laptop
        .store
        .changes_since(&pair.phone.store.seen().unwrap())
        .unwrap();
    let result = other.store.merge(&gap);
    assert!(matches!(result, Err(Error::MissingChanges)));

    let mut delta = pair.laptop.store.changes_since(&Seen::new()).unwrap();
    delta.format += 1;
    let result = other.store.merge(&delta);
    assert!(matches!(result, Err(Error::OtherSyncFormat)));

    // If anything is wrong, nothing is merged.
    delta.format -= 1;
    delta.fields.last_mut().unwrap().value = serde_json::json!([1]);
    let before = other.everything();
    for field in &mut delta.fields {
        if field.name == "title" {
            field.value = serde_json::json!(7);
        }
    }
    other.store.merge(&delta).unwrap_err();
    assert_eq!(other.everything(), before);
    assert!(other.store.seen().unwrap().is_empty());
    sync(&mut other, &mut pair.phone);
}

/// Numbers that look random but are the same in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % sides
    }

    fn pick<T: Clone>(&mut self, from: &[T]) -> Option<T> {
        (!from.is_empty()).then(|| from[self.roll(from.len())].clone())
    }
}

/// Does something a user could do, if there is something to do it with.
fn act(store: &mut Store, dice: &mut Dice, name: String) {
    let now = ts("2026-12-28T09:00") + SignedDuration::from_hours(dice.roll(200) as i64);
    let week = range("2026-12-28T00:00", "2027-01-11T00:00");
    let list = dice.pick(&store.lists().unwrap());
    let calendar = dice.pick(&store.calendars().unwrap());
    let mut tasks = store.open_tasks().unwrap();
    tasks.extend(store.done_tasks(Timestamp::UNIX_EPOCH).unwrap());
    let task = dice.pick(&tasks);
    let occurrence = dice.pick(&store.occurrences(week, &tz()).unwrap());
    match (dice.roll(18), list, calendar, task, occurrence) {
        (0, ..) => store.save_list(&TaskList::new(name)).unwrap(),
        (1, ..) => store
            .save_calendar(&Calendar::new(name, "#000000"))
            .unwrap(),
        (2, Some(list), ..) if dice.roll(3) == 0 => drop(store.delete_list(list.id).unwrap()),
        (3, _, Some(calendar), ..) if dice.roll(3) == 0 => {
            store.delete_calendar(calendar.id).unwrap();
        }
        (4 | 5, Some(list), ..) => {
            let mut task = Task::new(list.id, name, now);
            task.steps = vec![Step::new("a"), Step::new("b")];
            if dice.roll(2) == 0 {
                task.planned_at = Some(now);
                task.repeat = Some(Recurrence::new("FREQ=DAILY").unwrap());
            }
            store.save_task(&task).unwrap();
        }
        (6 | 7, _, Some(calendar), ..) => {
            let start = now.to_zoned_datetime(tz());
            let mut event = Event::new(calendar.id, name, EventTime::Timed { start, minutes: 30 });
            if dice.roll(3) > 0 {
                event.repeat = Some(Recurrence::new("FREQ=DAILY;COUNT=9").unwrap());
            }
            store.save_event(&event).unwrap();
        }
        (8, .., Some(task), _) => {
            store.complete_task(task.id, now, &tz()).unwrap();
        }
        (9, .., Some(task), _) => store.reopen_task(task.id).unwrap(),
        (10, .., Some(task), _) => store.delete_task(task.id).unwrap(),
        (11, Some(list), _, Some(mut task), _) => {
            task.list_id = list.id;
            store.save_task(&task).unwrap();
        }
        (12, .., Some(mut task), _) => {
            match dice.roll(4) {
                0 => task.title = name,
                1 => task.steps.push(Step::new(name)),
                2 => drop(task.steps.pop()),
                _ => task.steps.reverse(),
            }
            store.save_task(&task).unwrap();
        }
        (13 | 14, _, Some(calendar), _, Some(o)) => {
            let mut event = o.event.clone();
            if event.repeat.take().is_some() {
                event.replaces = Some(Replaces {
                    series: event.id,
                    original_start: o.original_start(),
                });
            }
            event.calendar_id = calendar.id;
            event.time = EventTime::Timed {
                start: now.to_zoned_datetime(tz()),
                minutes: 15,
            };
            store.save_event(&event).unwrap();
        }
        (15, .., Some(o)) => store.cancel_occurrence(&o).unwrap(),
        (16, .., Some(o)) => store.delete_event(o.event.id).unwrap(),
        (17, .., Some(task), _) => {
            // Undo right after deleting.
            store.delete_task(task.id).unwrap();
            store.save_task(&task).unwrap();
        }
        _ => {}
    }
}

#[test]
fn any_changes_in_any_order_end_up_the_same() {
    std::thread::scope(|scope| {
        for first in 1..=8 {
            scope.spawn(move || (first..=160).step_by(8).for_each(live_through));
        }
    });
}

fn live_through(seed: u64) {
    let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut devices = [Device::new(), Device::new(), Device::new()];
    // The clocks disagree by up to half an hour.
    let ahead = [0, 0, 0].map(|_: i32| dice.roll(1800) as i64);
    for step in 0..80 {
        let device = dice.roll(3);
        let now = step * 60 + ahead[device];
        if dice.roll(6) == 0 {
            let other = (device + 1 + dice.roll(2)) % 3;
            let [a, b] = devices.get_disjoint_mut([device, other]).unwrap();
            a.at(now);
            a.pull(b);
        } else {
            act(devices[device].at(now), &mut dice, format!("a{step}"));
        }
    }
    for _ in 0..3 {
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let [a, b] = devices.get_disjoint_mut([a, b]).unwrap();
            a.pull(b);
            b.pull(a);
        }
    }
    let [a, b, c] = &mut devices;
    assert_same(a, b, &format!("seed {seed}"));
    assert_same(b, c, &format!("seed {seed}"));
    sync(a, b);
    // A device built only from the changes must match one that lived
    // through them.
    let mut fresh = Device::new();
    sync(&mut fresh, c);
    assert_same(&fresh, a, &format!("seed {seed}"));
}

#[test]
fn replacement_ids_depend_on_the_occurrence_only() {
    let class = EventId::new();
    let id = |start: &str| {
        EventId::for_occurrence(&Replaces {
            series: class,
            original_start: start.parse().unwrap(),
        })
    };
    assert_eq!(id("2026-12-29T09:00"), id("2026-12-29T09:00:00"));
    assert_ne!(id("2026-12-29T09:00"), id("2026-12-30T09:00"));
}

#[test]
fn an_exact_time_wins_over_a_whole_day() {
    let mut pair = Pair::new();
    let mut timed = pair.task.clone();
    timed.planned_at = Some(ts("2026-12-28T08:15"));
    let mut all_day = pair.task.clone();
    all_day.planned_day = Some("2026-12-29".parse().unwrap());
    pair.laptop.at(1).update_task(&pair.task, &timed).unwrap();
    pair.phone.at(2).update_task(&pair.task, &all_day).unwrap();
    pair.sync();
    for device in [&pair.laptop, &pair.phone] {
        let task = device.store.task(timed.id).unwrap().unwrap();
        assert_eq!(task.planned_at, timed.planned_at);
        assert_eq!(task.planned_day, None);
    }
}
