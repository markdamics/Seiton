mod common;

use common::tz;
use jiff::{civil::DateTime, tz::TimeZone};
use seiton_core::{Error, Recurrence};

fn dt(text: &str) -> DateTime {
    text.parse().unwrap()
}

fn starts(rule: &str, first: &str) -> Vec<String> {
    Recurrence::new(rule)
        .unwrap()
        .starts(dt(first), &tz())
        .unwrap()
        .take(5)
        .map(|start| start.strftime("%m-%d %H:%M").to_string())
        .collect()
}

#[test]
fn expands_rules() {
    assert_eq!(
        starts("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=3", "2026-12-28T08:15"),
        ["12-28 08:15", "12-30 08:15", "01-04 08:15"]
    );
    assert_eq!(
        starts("RRULE:FREQ=MONTHLY;BYDAY=-1FR;COUNT=2", "2026-12-25T10:00"),
        ["12-25 10:00", "01-29 10:00"]
    );
}

#[test]
fn until_includes_the_last_day() {
    let expected = ["12-28 23:30", "12-29 23:30"];
    for until in ["20261229", "20261229T233000", "20261229T223000Z"] {
        let rule = format!("FREQ=DAILY;UNTIL={until}");
        assert_eq!(starts(&rule, "2026-12-28T23:30"), expected, "{until}");
    }
}

#[test]
fn until_before_the_start_happens_once() {
    assert_eq!(
        starts("FREQ=DAILY;UNTIL=19990101", "2026-12-28T09:00"),
        ["12-28 09:00"]
    );
}

#[test]
fn first_start_counts_even_if_the_rule_skips_it() {
    assert_eq!(
        starts("FREQ=WEEKLY;BYDAY=TU;COUNT=2", "2026-12-28T09:00")[..2],
        ["12-28 09:00", "12-29 09:00"]
    );
}

#[test]
fn leaves_out_cancelled_starts() {
    let mut repeat = Recurrence::new("FREQ=DAILY;COUNT=3").unwrap();
    repeat.except.push(dt("2026-12-29T09:00"));
    let starts: Vec<_> = repeat
        .starts(dt("2026-12-28T09:00"), &tz())
        .unwrap()
        .collect();
    assert_eq!(starts, [dt("2026-12-28T09:00"), dt("2026-12-30T09:00")]);
}

#[test]
fn rejects_bad_rules() {
    for rule in [
        "",
        "FREQ=SOMETIMES",
        "every monday",
        "FREQ=DAILY\nEXDATE:20260101T000000Z",
        "FREQ=DAILY;UNTIL=soon",
    ] {
        assert!(Recurrence::new(rule).is_err(), "{rule:?}");
    }
    assert!(matches!(
        Recurrence::new("FREQ=X"),
        Err(Error::InvalidRule(_))
    ));
}

#[test]
fn rejects_rules_that_never_happen() {
    assert!(Recurrence::new("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30").is_err());
}

#[test]
fn json_is_checked_too() {
    let repeat = Recurrence::new("FREQ=DAILY;UNTIL=19990101").unwrap();
    let json = serde_json::to_string(&repeat).unwrap();
    assert_eq!(serde_json::from_str::<Recurrence>(&json).unwrap(), repeat);
    assert!(serde_json::from_str::<Recurrence>(r#"{"rule":"FREQ=X"}"#).is_err());
}

#[test]
fn advance_keeps_the_rhythm_and_the_count() {
    let repeat = Recurrence::new("FREQ=DAILY;INTERVAL=2;COUNT=5").unwrap();
    let first = dt("2026-12-01T09:00");
    let (next, repeat) = repeat
        .advance(first, dt("2026-12-04T12:00"), &TimeZone::UTC)
        .unwrap()
        .unwrap();
    // 1, 3, 5, 7, 9: two are over, three are left.
    assert_eq!(next, dt("2026-12-05T09:00"));
    assert_eq!(repeat.rule(), "FREQ=DAILY;INTERVAL=2;COUNT=3");
    let end = repeat
        .advance(next, dt("2026-12-09T09:00"), &TimeZone::UTC)
        .unwrap();
    assert!(end.is_none());
}
