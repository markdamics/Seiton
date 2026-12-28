mod common;

use common::{World, at, range, ts, tz};
use seiton_core::{Error, EventTime, Recurrence, Step, Store, Task};

/// A task with three steps, opened in an editor.
fn opened() -> (World, Task) {
    let mut world = World::new();
    let mut task = world.new_task("Move house");
    task.steps = ["Pack", "Load", "Drive"].map(Step::new).into();
    world.store.save_task(&task).unwrap();
    let task = world.store.task(task.id).unwrap().unwrap();
    (world, task)
}

fn steps(task: &Task) -> Vec<&str> {
    task.steps.iter().map(|step| &*step.title).collect()
}

/// What happens to the stored task while the editor is open.
fn meanwhile(store: &mut Store, task: &Task, change: impl FnOnce(&mut Task)) {
    let mut task = task.clone();
    change(&mut task);
    store.save_task(&task).unwrap();
}

#[test]
fn an_edit_keeps_what_changed_meanwhile() {
    let (mut world, before) = opened();
    let now = ts("2026-12-28T09:00");
    meanwhile(&mut world.store, &before, |task| {
        task.title = "Move to the new house".into();
        task.completed_at = Some(now);
    });
    let mut after = before.clone();
    after.notes = "Ask Márk for his van".into();
    let updated = world.store.update_task(&before, &after).unwrap();
    assert_eq!(updated.title, "Move to the new house");
    assert_eq!(updated.notes, "Ask Márk for his van");
    assert_eq!(updated.completed_at, Some(now));
    assert_eq!(world.store.task(before.id).unwrap(), Some(updated));
}

#[test]
fn the_edit_wins_for_what_the_user_changed() {
    let (mut world, before) = opened();
    meanwhile(&mut world.store, &before, |task| {
        task.title = "Other".into()
    });
    let mut after = before.clone();
    after.title = "Mine".into();
    after.minutes = Some(90);
    let updated = world.store.update_task(&before, &after).unwrap();
    assert_eq!((&*updated.title, updated.minutes), ("Mine", Some(90)));
}

#[test]
fn values_can_be_cleared() {
    let (mut world, mut before) = opened();
    before.minutes = Some(20);
    before.repeat = Some(Recurrence::new("FREQ=DAILY").unwrap());
    world.store.save_task(&before).unwrap();
    let mut after = before.clone();
    after.minutes = None;
    after.repeat = None;
    assert_eq!(world.store.update_task(&before, &after).unwrap(), after);
}

#[test]
fn steps_are_edited_one_by_one() {
    let (mut world, before) = opened();
    meanwhile(&mut world.store, &before, |task| {
        task.steps[0].done = true;
        task.steps.remove(1);
        task.steps.insert(1, Step::new("Call Anna"));
    });
    let mut after = before.clone();
    after.steps[0].title = "Pack boxes".into();
    after.steps[1].done = true; // Was removed meanwhile, and stays that way.
    after.steps.push(Step::new("Unload"));
    let updated = world.store.update_task(&before, &after).unwrap();
    assert_eq!(
        steps(&updated),
        ["Pack boxes", "Call Anna", "Drive", "Unload"]
    );
    assert!(updated.steps[0].done);

    // Sending the same edit again changes nothing.
    assert_eq!(world.store.update_task(&before, &after).unwrap(), updated);
}

#[test]
fn steps_can_be_reordered_and_removed() {
    let (mut world, before) = opened();
    meanwhile(&mut world.store, &before, |task| {
        task.steps.insert(1, Step::new("Label"));
    });
    let mut after = before.clone();
    after.steps.swap(0, 2);
    let updated = world.store.update_task(&before, &after).unwrap();
    assert_eq!(steps(&updated), ["Drive", "Load", "Pack", "Label"]);

    let mut after = updated.clone();
    after.steps.remove(1);
    let updated = world.store.update_task(&updated, &after).unwrap();
    assert_eq!(steps(&updated), ["Drive", "Pack", "Label"]);
}

#[test]
fn deleted_items_are_not_brought_back() {
    let (mut world, task) = opened();
    let event = world.event("Dentist", "2026-12-28T14:30", 45);
    world.store.delete_task(task.id).unwrap();
    world.store.delete_event(event.id).unwrap();
    let mut after = task.clone();
    after.title = "Changed".into();
    let result = world.store.update_task(&task, &after);
    assert!(matches!(result, Err(Error::Deleted)));
    let result = world.store.update_event(&event, &event);
    assert!(matches!(result, Err(Error::Deleted)));
    assert_eq!(world.store.task(task.id).unwrap(), None);
}

#[test]
fn an_edit_is_for_one_item() {
    let (mut world, task) = opened();
    let other = world.new_task("Other");
    let result = world.store.update_task(&task, &other);
    assert!(matches!(result, Err(Error::Invalid(_))));
}

#[test]
fn moving_a_series_keeps_a_cancellation_made_meanwhile() {
    let mut world = World::new();
    let mut before = world.new_event("Class", "2026-12-28T09:00", 60);
    let mut repeat = Recurrence::new("FREQ=DAILY;COUNT=5").unwrap();
    repeat.except = vec!["2026-12-29T09:00".parse().unwrap()];
    before.repeat = Some(repeat);
    world.store.save_event(&before).unwrap();
    let week = range("2026-12-28T00:00", "2027-01-04T00:00");
    let found = world.store.occurrences(week, &tz()).unwrap();
    world.store.cancel_occurrence(&found[1]).unwrap(); // The 30th

    let mut after = before.clone();
    after.location = "Room 2".into();
    after.time = EventTime::Timed {
        start: at("2026-12-28T09:00"),
        minutes: 90,
    };
    after.repeat.as_mut().unwrap().except.clear(); // Puts back the 29th.
    let updated = world.store.update_event(&before, &after).unwrap();
    assert_eq!(updated.location, "Room 2");
    assert_eq!(updated.time, after.time);
    assert_eq!(
        updated.repeat.as_ref().unwrap().except,
        ["2026-12-30T09:00".parse().unwrap()]
    );
    assert_eq!(world.store.event(before.id).unwrap(), Some(updated));
}

#[test]
fn calendars_and_settings_are_edited_by_field() {
    let mut world = World::new();
    let before = world.calendar.clone();
    let mut other = before.clone();
    other.color = "#123456".into();
    world.store.save_calendar(&other).unwrap();
    let mut after = before.clone();
    after.name = "Private".into();
    let updated = world.store.update_calendar(&before, &after).unwrap();
    assert_eq!((&*updated.name, &*updated.color), ("Private", "#123456"));
    assert_eq!(world.store.calendars().unwrap(), [updated]);

    let before = world.store.settings().unwrap();
    let mut other = before.clone();
    other.task_minutes = 45;
    world.store.save_settings(&other).unwrap();
    let mut after = before.clone();
    after.event_minutes = 90;
    let updated = world.store.update_settings(&before, &after).unwrap();
    assert_eq!((updated.task_minutes, updated.event_minutes), (45, 90));
    assert_eq!(world.store.settings().unwrap(), updated);
}
