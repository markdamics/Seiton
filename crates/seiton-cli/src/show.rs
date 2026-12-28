//! Turns items into lines of text.

use jiff::{Timestamp, tz::TimeZone};
use seiton_api::Agenda;
use seiton_core::{EventTime, Interval, ItemId, SearchHit, Settings, Task};

/// Such as `Mon 28 Dec 14:00`.
pub fn day_and_time(at: Timestamp, tz: &TimeZone) -> String {
    tz.to_datetime(at).strftime("%a %-d %b %H:%M").to_string()
}

/// Such as `13:00–14:00`.
pub fn times(interval: &Interval, tz: &TimeZone) -> String {
    let time = |at| tz.to_datetime(at).strftime("%H:%M").to_string();
    format!("{}–{}", time(interval.start), time(interval.end))
}

pub fn task(task: &Task, tz: &TimeZone) -> String {
    let mut line = format!("{}  {}", short_id(&task.id.to_string()), task.title);
    if let Some(start) = task.planned_at {
        line += &format!("  {}", day_and_time(start, tz));
    }
    if let Some(day) = task.planned_day {
        line += &format!("  {}", day.strftime("%a %-d %b"));
    }
    if let Some(minutes) = task.minutes {
        line += &format!("  {minutes} min");
    }
    if let Some(due) = task.due {
        line += &format!("  due {}", due.strftime("%a %-d %b"));
    }
    if task.repeat.is_some() {
        line += "  repeats";
    }
    line
}

pub fn event(title: &str, location: &str, time: &EventTime) -> String {
    let when = match time {
        EventTime::Timed { start, minutes } => {
            format!("{}  {minutes} min", start.strftime("%a %-d %b %H:%M"))
        }
        EventTime::AllDay { start, days: 1 } => start.strftime("%a %-d %b").to_string(),
        EventTime::AllDay { start, days } => {
            format!("{}  {days} days", start.strftime("%a %-d %b"))
        }
    };
    let place = if location.is_empty() { "" } else { "  " };
    format!("{title}  {when}{place}{location}")
}

pub fn hit(hit: &SearchHit) -> String {
    let (kind, id) = match hit.item {
        ItemId::Task(id) => ("task", id.to_string()),
        ItemId::Event(id) => ("event", id.to_string()),
        ItemId::Mail(id) => ("mail", id.to_string()),
    };
    format!("{kind:5}  {}  {}", short_id(&id), hit.title)
}

/// Events and tasks together in order, with a heading for each day.
pub fn agenda(agenda: &Agenda, settings: &Settings, tz: &TimeZone) -> seiton_core::Result<String> {
    let mut items = Vec::new();
    for occurrence in &agenda.occurrences {
        let all_day = matches!(occurrence.time, EventTime::AllDay { .. });
        // Converted to the time zone of the user, unlike `EventTime` itself.
        let interval = occurrence.time.interval(tz)?;
        let when = if all_day {
            "all day".to_owned()
        } else {
            times(&interval, tz)
        };
        items.push((
            interval.start,
            !all_day,
            when,
            occurrence.event.title.clone(),
        ));
    }
    for task in &agenda.tasks {
        if let Some(interval) = task.interval(settings, tz)? {
            let mark = if task.is_done() { "[x]" } else { "[ ]" };
            let title = format!("{mark} {}", task.title);
            let all_day = task.is_all_day();
            let when = if all_day {
                "all day".to_owned()
            } else {
                times(&interval, tz)
            };
            items.push((interval.start, !all_day, when, title));
        }
    }
    items.sort();

    let mut text = String::new();
    let mut last_day = None;
    for (start, _, when, title) in items {
        let day = tz.to_datetime(start).date();
        if last_day != Some(day) {
            text += &format!("{}\n", day.strftime("%A %-d %B"));
            last_day = Some(day);
        }
        text += &format!("  {when:11}  {title}\n");
    }
    Ok(text)
}

fn short_id(id: &str) -> &str {
    &id[id.len() - 6..]
}

#[cfg(test)]
mod tests {
    use seiton_core::{CalendarId, Event, ListId, Occurrence};

    use super::*;

    #[test]
    fn agenda_in_order_under_each_day() {
        let tz = TimeZone::get("Europe/Budapest").unwrap();
        let occurrence = |title: &str, time: EventTime| Occurrence {
            event: Event::new(CalendarId::new(), title, time.clone()),
            time,
        };
        let mut groceries = Task::new(ListId::new(), "Groceries", Timestamp::UNIX_EPOCH);
        groceries.planned_at = Some("2026-12-28T07:00:00Z".parse().unwrap());
        let mut taxes = Task::new(ListId::new(), "Taxes", Timestamp::UNIX_EPOCH);
        taxes.planned_day = Some("2026-12-29".parse().unwrap());
        let agenda = Agenda {
            occurrences: vec![
                occurrence(
                    "Birthday",
                    EventTime::AllDay {
                        start: "2026-12-28".parse().unwrap(),
                        days: 1,
                    },
                ),
                // Elsewhere, but shown in the user's time.
                occurrence(
                    "Call",
                    EventTime::Timed {
                        start: "2026-12-29T09:00[Europe/London]".parse().unwrap(),
                        minutes: 60,
                    },
                ),
            ],
            tasks: vec![groceries, taxes],
        };
        assert_eq!(
            super::agenda(&agenda, &Settings::default(), &tz).unwrap(),
            "Monday 28 December\n  all day      Birthday\n  08:00–08:30  [ ] Groceries\n\
             Tuesday 29 December\n  all day      [ ] Taxes\n  10:00–11:00  Call\n"
        );
    }
}
