mod common;

use common::{World, local, range, ts, tz};
use jiff::civil::{date, time};
use seiton_core::{
    Interval,
    planner::{free_time, planning_day, suggest_starts},
};

fn times(free: &[Interval]) -> Vec<String> {
    let show = |i: &Interval| format!("{} - {}", local(i.start), local(i.end));
    free.iter().map(show).collect()
}

#[test]
fn free_time_of_the_design_day() {
    let world = World::design_week();
    let free = world.store.free_time(date(2026, 12, 29), &tz()).unwrap();
    assert_eq!(
        times(&free),
        [
            "Tue 08:00 - Tue 09:00",
            "Tue 09:45 - Tue 10:00",
            "Tue 12:00 - Tue 12:30",
            "Tue 13:30 - Tue 15:00",
            "Tue 16:00 - Tue 20:00",
        ]
    );
}

#[test]
fn suggestions_match_the_quick_add_design() {
    let world = World::design_week();
    let day = date(2026, 12, 29);
    let starts = world
        .store
        .suggest_starts(day, 20, ts("2026-12-29T14:00"), 3, &tz())
        .unwrap();
    let starts: Vec<_> = starts.into_iter().map(local).collect();
    assert_eq!(starts, ["Tue 14:00", "Tue 16:00", "Tue 17:00"]);
}

#[test]
fn plans_a_task_in_the_first_free_time() {
    let mut world = World::design_week();
    let task = world.new_task("Send signed lease");
    world.store.save_task(&task).unwrap();

    // The design shows "fits today at 12:00".
    let now = ts("2026-12-28T10:55");
    let start = world.store.plan_task(task.id, now, &tz()).unwrap();
    assert_eq!(start.map(local).as_deref(), Some("Mon 12:00"));
    let planned = world.store.task(task.id).unwrap().unwrap();
    assert_eq!(planned.planned_at, start);

    // Its own time doesn't stand in its way.
    assert_eq!(world.store.plan_task(task.id, now, &tz()).unwrap(), start);
}

#[test]
fn plans_on_a_later_day_when_today_is_over() {
    let mut world = World::design_week();
    let mut task = world.new_task("Long read");
    task.minutes = Some(120);
    world.store.save_task(&task).unwrap();
    let start = world
        .store
        .first_free_start(task.id, ts("2026-12-28T19:00"), &tz())
        .unwrap();
    assert_eq!(start.map(local).as_deref(), Some("Tue 16:00"));
}

#[test]
fn a_task_longer_than_the_day_has_no_free_time() {
    let mut world = World::new();
    let mut task = world.new_task("Everything");
    task.minutes = Some(24 * 60);
    world.store.save_task(&task).unwrap();
    let start = world
        .store
        .plan_task(task.id, ts("2026-12-28T08:00"), &tz())
        .unwrap();
    assert_eq!(start, None);
}

#[test]
fn done_tasks_do_not_take_up_time() {
    let mut world = World::new();
    let task = world.task("Gym", "2026-12-28T08:00", 720);
    let day = date(2026, 12, 28);
    assert!(world.store.free_time(day, &tz()).unwrap().is_empty());
    world
        .store
        .complete_task(task.id, ts("2026-12-28T09:00"), &tz())
        .unwrap();
    assert_eq!(world.store.free_time(day, &tz()).unwrap().len(), 1);
}

#[test]
fn a_day_may_run_past_midnight() {
    let mut world = World::new();
    let mut settings = world.store.settings().unwrap();
    settings.day_start = time(14, 0, 0, 0);
    settings.day_end = time(2, 0, 0, 0);
    world.store.save_settings(&settings).unwrap();
    let task = world.new_task("Late work");
    world.store.save_task(&task).unwrap();
    let start = world
        .store
        .plan_task(task.id, ts("2026-12-29T00:30"), &tz())
        .unwrap();
    assert_eq!(start.map(local).as_deref(), Some("Tue 00:30"));
}

#[test]
fn planning_day_follows_clock_changes() {
    let settings = seiton_core::Settings {
        day_start: time(0, 0, 0, 0),
        day_end: time(0, 0, 0, 0),
        ..Default::default()
    };
    let hours = |day| {
        planning_day(day, &tz(), &settings)
            .unwrap()
            .length()
            .as_hours()
    };
    assert_eq!(hours(date(2026, 3, 29)), 23);
    assert_eq!(hours(date(2026, 10, 25)), 25);
}

#[test]
fn free_time_handles_overlaps_and_edges() {
    let day = range("2026-12-28T08:00", "2026-12-28T20:00");
    let busy = [
        range("2026-12-28T12:00", "2026-12-28T13:00"),
        range("2026-12-28T07:00", "2026-12-28T09:00"),
        range("2026-12-28T10:00", "2026-12-28T14:00"),
        range("2026-12-28T19:00", "2026-12-28T22:00"),
        range("2026-12-29T09:00", "2026-12-29T10:00"),
    ];
    assert_eq!(
        times(&free_time(day, &busy)),
        ["Mon 09:00 - Mon 10:00", "Mon 14:00 - Mon 19:00"]
    );
    assert_eq!(free_time(day, &[]), [day]);
    assert!(free_time(day, &[day]).is_empty());
}

#[test]
fn suggestions_start_on_round_minutes() {
    let free = [range("2026-12-28T08:00", "2026-12-28T12:00")];
    let after = ts("2026-12-28T10:52:30");
    let starts = suggest_starts(&free, 30, after, 5);
    let starts: Vec<_> = starts.into_iter().map(local).collect();
    assert_eq!(starts, ["Mon 10:55"]);
}
