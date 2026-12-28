mod common;

use common::{at, ts, tz};
use seiton_core::{CalendarId, Error, EventTime, ListId, QuickAdd, Settings, settings::WeekStart};

/// Monday 28 December 2026, 10:55, as in the design.
fn parse(text: &str) -> QuickAdd {
    QuickAdd::parse(text, &at("2026-12-28T10:55"), WeekStart::Monday)
}

/// Everything found, on one line: title | date time | minutes | due | repeat
fn read(text: &str) -> String {
    let q = parse(text);
    let mut parts = vec![q.title];
    if let Some(date) = q.date {
        let time = q.time.map(|t| t.strftime(" %H:%M").to_string());
        parts.push(format!("{date}{}", time.unwrap_or_default()));
    }
    parts.extend(q.minutes.map(|m| format!("{m} min")));
    parts.extend(q.due.map(|due| format!("due {due}")));
    parts.extend(q.repeat.map(|r| r.to_string()));
    parts.join(" | ")
}

#[track_caller]
fn check(cases: &[(&str, &str)]) {
    for (text, expected) in cases {
        assert_eq!(read(text), *expected, "for {text:?}");
    }
}

#[test]
fn example_from_the_design() {
    check(&[(
        "Call the bank tomorrow 14:00 for 20 min",
        "Call the bank | 2026-12-29 14:00 | 20 min",
    )]);
}

#[test]
fn dates() {
    check(&[
        ("Groceries today", "Groceries | 2026-12-28"),
        ("Dinner on Thursday", "Dinner | 2026-12-31"),
        ("Friday dentist", "dentist | 2027-01-01"),
        // Today is a Monday, so this is the next one.
        ("Standup monday", "Standup | 2027-01-04"),
        ("Dentist next friday", "Dentist | 2027-01-08"),
        ("Dentist next monday", "Dentist | 2027-01-04"),
        ("Plan trip next week", "Plan trip | 2027-01-04"),
        ("Pay rent in 3 days", "Pay rent | 2026-12-31"),
        ("Checkup in 2 weeks", "Checkup | 2027-01-11"),
        ("Return books 4 January", "Return books | 2027-01-04"),
        ("Return books on Jan 4th", "Return books | 2027-01-04"),
        ("Party 5 march 2028", "Party | 2028-03-05"),
        ("Trip 2027-02-10", "Trip | 2027-02-10"),
        ("Birthday 29 feb", "Birthday | 2028-02-29"),
        ("Tomorrow, call Anna", "call Anna | 2026-12-29"),
    ]);
}

#[test]
fn times() {
    check(&[
        ("Tea 14:00", "Tea | 2026-12-28 14:00"),
        // Already past today.
        ("Gym 8:15", "Gym | 2026-12-29 08:15"),
        // But not when the day was typed.
        ("Gym today 8:15", "Gym | 2026-12-28 08:15"),
        ("Tea at 16", "Tea | 2026-12-28 16:00"),
        ("Tea 2pm", "Tea | 2026-12-28 14:00"),
        ("Tea 2:30 pm", "Tea | 2026-12-28 14:30"),
        ("Tea at noon", "Tea | 2026-12-28 12:00"),
        ("Flight 12am", "Flight | 2026-12-29 00:00"),
        ("Stretch in 20 min", "Stretch | 2026-12-28 11:15"),
        ("Party in 14 hours", "Party | 2026-12-29 00:55"),
    ]);
}

#[test]
fn time_ranges() {
    check(&[
        ("Review 13:00-14:30", "Review | 2026-12-28 13:00 | 90 min"),
        ("Review 13:00 - 14:30", "Review | 2026-12-28 13:00 | 90 min"),
        (
            "Review from 13 to 15",
            "Review | 2026-12-28 13:00 | 120 min",
        ),
        ("Review 2-3pm", "Review | 2026-12-28 14:00 | 60 min"),
        ("Review 11-1pm", "Review | 2026-12-28 11:00 | 120 min"),
        ("Party 22:00-01:00", "Party | 2026-12-28 22:00 | 180 min"),
    ]);
}

#[test]
fn lengths() {
    check(&[
        ("Read for 1h30", "Read | 90 min"),
        ("Read for 1h 30m", "Read | 90 min"),
        ("Read for 1 hour 15 min", "Read | 75 min"),
        ("Read for 1.5 hours", "Read | 90 min"),
        ("Read for an hour", "Read | 60 min"),
        ("Read for half an hour", "Read | 30 min"),
        ("Read for 1 hour today", "Read | 2026-12-28 | 60 min"),
    ]);
}

#[test]
fn due_dates() {
    check(&[
        ("Send lease by Wednesday", "Send lease | due 2026-12-30"),
        (
            "Return books before 4 January",
            "Return books | due 2027-01-04",
        ),
        (
            "Send lease tomorrow 9:00 due friday",
            "Send lease | 2026-12-29 09:00 | due 2027-01-01",
        ),
    ]);
}

#[test]
fn repeats() {
    check(&[
        ("Gym every day 8:00", "Gym | 2026-12-29 08:00 | FREQ=DAILY"),
        (
            "Statistics every monday 8:15",
            "Statistics | 2027-01-04 08:15 | FREQ=WEEKLY;BYDAY=MO",
        ),
        (
            "Bins every tue and thu",
            "Bins | 2026-12-29 | FREQ=WEEKLY;BYDAY=TU,TH",
        ),
        (
            "Standup every weekday at 9",
            "Standup | 2026-12-29 09:00 | FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
        ),
        (
            "Water plants every 3 days",
            "Water plants | 2026-12-28 | FREQ=DAILY;INTERVAL=3",
        ),
        (
            "Clean every other week",
            "Clean | 2026-12-28 | FREQ=WEEKLY;INTERVAL=2",
        ),
    ]);
}

#[test]
fn leaves_other_words_in_the_title() {
    for text in [
        "Buy 3 apples",
        "Read chapter 3-4",
        "Notes from Friday",
        "Enjoy the sun",
        "Book sun hat",
        "Team weekly",
        "Stand by me",
        "Look for Anna",
        "Sign in form",
        "Pay every bill",
        "May want 50 chairs",
        "Call 221",
        "Score 25:99",
        "Fix \"RRULE:\" ; DROP",
        "Várj meg",
        "",
    ] {
        assert_eq!(read(text), text);
    }
}

#[test]
fn only_a_date_keeps_the_text_as_title() {
    check(&[("Tomorrow 14:00", "Tomorrow 14:00 | 2026-12-29 14:00")]);
}

#[test]
fn odd_input_does_not_panic() {
    for text in [
        "in",
        "every",
        "for",
        "at",
        "from",
        "next",
        "by",
        "every 0 days",
        "every 4294967295 days",
        "in 65535 months",
        "for 99999999999 hours",
        "é-pm",
        "2-épm",
        "-",
        "–",
        "14:00-",
        "-14:00",
        "for .",
        "for 1.2.3h",
        "31 february",
        "every mon and",
        "at 99",
        "at +5",
        "32 may",
    ] {
        parse(text);
    }
}

#[test]
fn makes_a_task() {
    let now = at("2026-12-28T10:55");
    let settings = Settings::default();
    let list = ListId::new();

    let task = parse("Call the bank tomorrow 14:00 for 20 min")
        .into_task(list, &now, &settings)
        .unwrap();
    assert_eq!(task.title, "Call the bank");
    assert_eq!(task.planned_at, Some(ts("2026-12-29T14:00")));
    assert_eq!(task.minutes, Some(20));
    assert_eq!(task.due, None);

    let task = parse("Call the bank tomorrow")
        .into_task(list, &now, &settings)
        .unwrap();
    assert_eq!(task.planned_at, None);
    assert_eq!(task.due, Some("2026-12-29".parse().unwrap()));
}

#[test]
fn makes_an_event() {
    let settings = Settings::default();
    let calendar = CalendarId::new();

    let event = parse("Lunch tuesday 12:30")
        .into_event(calendar, &tz(), &settings)
        .unwrap();
    let start = at("2026-12-29T12:30");
    assert_eq!(event.time, EventTime::Timed { start, minutes: 60 });
    assert_eq!(event.reminders[0].minutes_before, 10);

    let event = parse("Holiday 1 may")
        .into_event(calendar, &tz(), &settings)
        .unwrap();
    let start = "2027-05-01".parse().unwrap();
    assert_eq!(event.time, EventTime::AllDay { start, days: 1 });

    let result = parse("Lunch").into_event(calendar, &tz(), &settings);
    assert!(matches!(result, Err(Error::EventNeedsDate)));
}

#[test]
fn the_day_on_screen_is_meant_unless_another_is_typed() {
    let now = at("2026-12-28T10:55");
    let parse = |text: &str| {
        let day = Some(jiff::civil::date(2026, 12, 31));
        QuickAdd::parse_on(text, day, &now, WeekStart::Monday).date
    };
    let date = |month, day| {
        Some(jiff::civil::date(
            if month == 1 { 2027 } else { 2026 },
            month,
            day,
        ))
    };
    // Also for a time that has passed today.
    assert_eq!(parse("Gym 9:00"), date(12, 31));
    assert_eq!(parse("Gym 14:00"), date(12, 31));
    assert_eq!(parse("Gym tomorrow 14:00"), date(12, 29));
    assert_eq!(parse("Gym in 20 min"), date(12, 28));
    assert_eq!(parse("Class every monday"), date(1, 4));
    // Looking at a day isn't a deadline.
    assert_eq!(parse("Gym"), None);
}
