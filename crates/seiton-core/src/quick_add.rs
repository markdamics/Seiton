//! Turns one typed line into a task or event, such as
//! `Call the bank tomorrow 14:00 for 20 min`.
//!
//! Only phrases that clearly mean a date, time, length or repeat are taken out
//! of the title. When in doubt a word stays, because the app shows the result
//! while typing and an extra word is easier to spot than a missing one.

use jiff::{
    SignedDuration, ToSpan, ZonedDateTime,
    civil::{Date, DateTime, Time, Weekday, time},
    tz::TimeZone,
};
use serde::{Deserialize, Serialize};

use crate::{
    CalendarId, Error, Event, EventTime, ListId, Recurrence, Reminder, Result, Settings, Task,
    settings::WeekStart,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickAdd {
    pub title: String,
    /// Always set when there is a time or a repeat.
    pub date: Option<Date>,
    pub time: Option<Time>,
    pub minutes: Option<u32>,
    pub due: Option<Date>,
    pub repeat: Option<Recurrence>,
}

impl QuickAdd {
    /// `now` also says which time zone the user is in.
    pub fn parse(text: &str, now: &ZonedDateTime, week_start: WeekStart) -> Self {
        Self::parse_on(text, None, now, week_start)
    }

    /// Like [`parse`](Self::parse), for a user who is looking at `day`: that is
    /// the day meant by a time or a repeat without a date of its own.
    pub fn parse_on(
        text: &str,
        day: Option<Date>,
        now: &ZonedDateTime,
        week_start: WeekStart,
    ) -> Self {
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut parser = Parser {
            words: words.iter().map(|word| clean(word)).collect(),
            now: now.datetime(),
            week_start: week_start.into(),
            found: Found::default(),
        };
        let mut title = Vec::new();
        let mut i = 0;
        while i < words.len() {
            match parser.phrase(i) {
                0 => {
                    title.push(words[i]);
                    i += 1;
                }
                used => i += used,
            }
        }
        let title = title.join(" ");
        let title = title.trim_matches([' ', ',', ';', '-']);
        let found = parser.found;
        let date = found.first_date(day, now.datetime());
        Self {
            // "Tomorrow 14:00" has no other words, so show what was typed.
            title: if title.is_empty() { text.trim() } else { title }.to_owned(),
            date,
            time: found.time,
            minutes: found.minutes,
            due: found.due,
            repeat: found.repeat.and_then(|r| Recurrence::new(&r.rule()).ok()),
        }
    }

    /// A date without a time becomes the due date, so the task still shows up
    /// among those that need a time.
    pub fn into_task(
        self,
        list_id: ListId,
        now: &ZonedDateTime,
        settings: &Settings,
    ) -> Result<Task> {
        let mut task = Task::new(list_id, self.title, now.timestamp());
        task.due = self.due;
        match (self.date, self.time) {
            (Some(date), Some(time)) => {
                let start = date
                    .to_datetime(time)
                    .to_zoned_datetime(now.time_zone().clone())?;
                task.planned_at = Some(start.timestamp());
            }
            (Some(date), None) => task.due = task.due.or(Some(date)),
            _ => {}
        }
        task.minutes = self.minutes;
        task.repeat = self.repeat;
        if settings.remind_at_task_start {
            task.reminders.push(Reminder { minutes_before: 0 });
        }
        Ok(task)
    }

    /// A date without a time becomes an all-day event.
    pub fn into_event(
        self,
        calendar_id: CalendarId,
        tz: &TimeZone,
        settings: &Settings,
    ) -> Result<Event> {
        let date = self.date.or(self.due).ok_or(Error::EventNeedsDate)?;
        let time = match self.time {
            Some(time) => EventTime::Timed {
                start: date.to_datetime(time).to_zoned_datetime(tz.clone())?,
                minutes: self.minutes.unwrap_or(settings.event_minutes),
            },
            None => EventTime::AllDay {
                start: date,
                days: 1,
            },
        };
        let mut event = Event::new(calendar_id, self.title, time);
        event.repeat = self.repeat;
        if self.time.is_some() {
            event.reminders.push(Reminder {
                minutes_before: settings.event_reminder_minutes,
            });
        }
        Ok(event)
    }
}

#[derive(Default)]
struct Found {
    date: Option<Date>,
    time: Option<Time>,
    minutes: Option<u32>,
    due: Option<Date>,
    repeat: Option<Repeat>,
}

struct Repeat {
    unit: &'static str,
    every: u32,
    weekdays: Vec<Weekday>,
}

impl Repeat {
    fn rule(&self) -> String {
        let mut rule = format!("FREQ={}", self.unit);
        if self.every > 1 {
            rule += &format!(";INTERVAL={}", self.every);
        }
        if !self.weekdays.is_empty() {
            let days: Vec<_> = self.weekdays.iter().map(|day| rule_name(*day)).collect();
            rule += &format!(";BYDAY={}", days.join(","));
        }
        rule
    }
}

impl Found {
    /// The date meant, filling in what was left out: "14:00" is the next 14:00,
    /// and "every Monday" starts on the next Monday. With a `day`, they are on
    /// or after that one.
    fn first_date(&self, day: Option<Date>, now: DateTime) -> Option<Date> {
        if self.date.is_none() && self.time.is_none() && self.repeat.is_none() {
            return None;
        }
        let given = self.date.or(day);
        let mut date = given.unwrap_or_else(|| now.date());
        // Leave a date that was given alone, even when it is in the past.
        if given.is_none() && self.time.is_some_and(|time| time <= now.time()) {
            date = date.tomorrow().ok()?;
        }
        if let Some(repeat) = &self.repeat
            && !repeat.weekdays.is_empty()
        {
            while !repeat.weekdays.contains(&date.weekday()) {
                date = date.tomorrow().ok()?;
            }
        }
        Some(date)
    }
}

/// How many words a phrase takes up, and what it means.
type Match<T> = Option<(usize, T)>;

struct Parser {
    /// Lowercase and without punctuation around them.
    words: Vec<String>,
    now: DateTime,
    week_start: Weekday,
    found: Found,
}

impl Parser {
    fn word(&self, i: usize) -> &str {
        self.words.get(i).map_or("", String::as_str)
    }

    /// Reads one phrase at `i` and returns its number of words, or 0 if there
    /// is none. Only the first date, time and so on counts.
    fn phrase(&mut self, i: usize) -> usize {
        if self.found.repeat.is_none()
            && let Some((used, repeat)) = self.repeat(i)
        {
            self.found.repeat = Some(repeat);
            return used;
        }
        if self.found.due.is_none()
            && matches!(self.word(i), "by" | "due" | "before")
            && let Some((used, date)) = self.date(i + 1)
        {
            self.found.due = Some(date);
            return used + 1;
        }
        if self.found.minutes.is_none()
            && self.word(i) == "for"
            && let Some((used, minutes)) = self.length(i + 1)
        {
            self.found.minutes = Some(minutes);
            return used + 1;
        }
        if self.found.date.is_none()
            && self.found.time.is_none()
            && self.word(i) == "in"
            && let Some((used, minutes)) = self.length(i + 1)
        {
            let at = self
                .now
                .saturating_add(SignedDuration::from_mins(minutes.into()));
            self.found.date = Some(at.date());
            self.found.time = Some(time(at.hour(), at.minute(), 0, 0));
            return used + 1;
        }
        if self.found.time.is_none()
            && let Some((used, (start, minutes))) = self.time(i)
        {
            self.found.time = Some(start);
            self.found.minutes = self.found.minutes.or(minutes);
            return used;
        }
        if self.found.date.is_none()
            && let Some((used, date)) = self.date(i)
        {
            self.found.date = Some(date);
            return used;
        }
        0
    }

    /// `every day`, `every other week`, `every 3 months`, `every mon and wed`
    fn repeat(&self, i: usize) -> Match<Repeat> {
        if self.word(i) != "every" {
            return None;
        }
        let (every, at) = match self.word(i + 1) {
            "other" => (2, i + 2),
            word => match word.parse() {
                Ok(0) => return None,
                Ok(every) => (every, i + 2),
                Err(_) => (1, i + 1),
            },
        };
        let simple = |unit| Repeat {
            unit,
            every,
            weekdays: Vec::new(),
        };
        let repeat = match self.word(at) {
            "day" | "days" => simple("DAILY"),
            "week" | "weeks" => simple("WEEKLY"),
            "month" | "months" => simple("MONTHLY"),
            "year" | "years" => simple("YEARLY"),
            "weekday" if every == 1 => Repeat {
                weekdays: Weekday::Monday.cycle_forward().take(5).collect(),
                ..simple("WEEKLY")
            },
            word => {
                let mut weekdays = vec![weekday(word)?];
                let mut end = at + 1;
                loop {
                    let next = if self.word(end) == "and" {
                        end + 1
                    } else {
                        end
                    };
                    let Some(day) = weekday(self.word(next)) else {
                        break;
                    };
                    if !weekdays.contains(&day) {
                        weekdays.push(day);
                    }
                    end = next + 1;
                }
                return Some((
                    end - i,
                    Repeat {
                        weekdays,
                        ..simple("WEEKLY")
                    },
                ));
            }
        };
        Some((at + 1 - i, repeat))
    }

    /// `20 min`, `1h30`, `1.5 hours`, `1 hour 15 min`, `half an hour`
    fn length(&self, i: usize) -> Match<u32> {
        match (self.word(i), self.word(i + 1), self.word(i + 2)) {
            ("half", "an", "hour") => return Some((3, 30)),
            ("half", "hour", _) => return Some((2, 30)),
            ("a" | "an" | "one", "hour", _) => return Some((2, 60)),
            _ => {}
        }
        // Join up to four words, longest first, so "1 hour 15 min" and
        // "1h 15m" read the same as "1h15m".
        (1..=4).rev().find_map(|used| {
            let words = self.words.get(i..i + used)?;
            Some((used, length(&words.concat())?))
        })
    }

    /// `14:00`, `at 14`, `2pm`, `14:00-15:30`, `from 2 to 3 pm`, with the
    /// length if there is an end.
    fn time(&self, i: usize) -> Match<(Time, Option<u32>)> {
        let prefix = usize::from(matches!(self.word(i), "at" | "from"));
        let at = i + prefix;
        if let Some((start, end)) = self.word(at).split_once(['-', '–']) {
            // "3-4" alone could be anything, but "at 3-4" or "3-4pm" is a time.
            let clear = prefix == 1 || is_clear_time(start) || is_clear_time(end);
            let range = clear.then(|| time_range(start, end)).flatten()?;
            return Some((prefix + 1, range));
        }
        let (used, start) = self.clock_word(at)?;
        let next = at + used;
        if matches!(self.word(next), "to" | "until" | "till" | "-" | "–")
            && let Some((end_used, end)) = self.clock_word(next + 1)
            && (is_clear_time(&start) || is_clear_time(&end) || prefix == 1)
            && let Some(range) = time_range(&start, &end)
        {
            return Some((prefix + used + 1 + end_used, range));
        }
        // A lone number is only a time after "at".
        if is_clear_time(&start) || self.word(i) == "at" {
            return Some((prefix + used, (clock(&start)?, None)));
        }
        None
    }

    /// One time as a single word, joining `2 pm` into `2pm`.
    fn clock_word(&self, i: usize) -> Match<String> {
        let word = self.word(i);
        if let suffix @ ("am" | "pm") = self.word(i + 1) {
            let joined = format!("{word}{suffix}");
            if clock(&joined).is_some() {
                return Some((2, joined));
            }
        }
        clock(word)?;
        Some((1, word.to_owned()))
    }

    /// `tomorrow`, `on friday`, `next week`, `in 3 days`, `4 january`, `jan 4`
    fn date(&self, i: usize) -> Match<Date> {
        let today = self.now.date();
        let word = self.word(i);
        let next = self.word(i + 1);
        match word {
            "today" | "tonight" => return Some((1, today)),
            "tomorrow" => return Some((1, today.tomorrow().ok()?)),
            "on" | "this" => {
                // "on" makes it clear that a weekday is meant.
                if let Some(day) = weekday(next) {
                    return Some((2, after(today, day)?));
                }
                let (used, date) = self.date_with_month(i + 1)?;
                return Some((used + 1, date));
            }
            "next" => {
                let next_week = today
                    .checked_add(1.week())
                    .ok()?
                    .checked_sub(i64::from(today.weekday().since(self.week_start)).days())
                    .ok()?;
                if next == "week" {
                    return Some((2, next_week));
                }
                let day = weekday(next)?;
                let days = i64::from(day.since(self.week_start));
                return Some((2, next_week.checked_add(days.days()).ok()?));
            }
            "in" => {
                let count: i64 = match next {
                    "a" | "one" => 1,
                    _ => next.parse::<u16>().ok()?.into(),
                };
                let span = match self.word(i + 2) {
                    "day" | "days" => count.days(),
                    "week" | "weeks" => count.weeks(),
                    "month" | "months" => count.months(),
                    _ => return None,
                };
                return Some((3, today.checked_add(span).ok()?));
            }
            _ => {}
        }
        if let Some(day) = weekday(word) {
            let previous = i.checked_sub(1).map_or("", |i| self.word(i));
            // "Notes from Friday" and "enjoy the sun" are not about when.
            if matches!(previous, "from" | "the" | "of" | "last") {
                return None;
            }
            // These are also words, so they need to be followed by a time or
            // end the line.
            let clear = !matches!(word, "sat" | "sun" | "wed")
                || matches!(next, "" | "at" | "for")
                || next.starts_with(|c: char| c.is_ascii_digit());
            return clear.then(|| Some((1, after(today, day)?))).flatten();
        }
        self.date_with_month(i)
    }

    fn date_with_month(&self, i: usize) -> Match<Date> {
        let word = self.word(i);
        if word.len() == 10
            && let Ok(date) = Date::strptime("%Y-%m-%d", word)
        {
            return Some((1, date));
        }
        let next = self.word(i + 1);
        let (day, month) = match (day_number(word), month(next)) {
            (Some(day), Some(month)) => (day, month),
            _ => (day_number(next)?, month(word)?),
        };
        if let Ok(year @ 1900..=2999) = self.word(i + 2).parse() {
            return Some((3, Date::new(year, month, day).ok()?));
        }
        let today = self.now.date();
        // Up to eight years ahead, because 29 February doesn't come every year.
        let date = (today.year()..=today.year() + 8)
            .filter_map(|year| Date::new(year, month, day).ok())
            .find(|date| *date >= today)?;
        Some((2, date))
    }
}

fn clean(word: &str) -> String {
    word.trim_matches([',', '.', ';', '!', '?', '(', ')'])
        .to_lowercase()
}

/// The first `day` after `today`. Typing "Monday" on a Monday means next week,
/// as there is "today" for the other meaning.
fn after(today: Date, day: Weekday) -> Option<Date> {
    today.nth_weekday(1, day).ok()
}

fn weekday(word: &str) -> Option<Weekday> {
    Some(match word {
        "monday" | "mon" => Weekday::Monday,
        "tuesday" | "tue" | "tues" => Weekday::Tuesday,
        "wednesday" | "wed" => Weekday::Wednesday,
        "thursday" | "thu" | "thur" | "thurs" => Weekday::Thursday,
        "friday" | "fri" => Weekday::Friday,
        "saturday" | "sat" => Weekday::Saturday,
        "sunday" | "sun" => Weekday::Sunday,
        _ => return None,
    })
}

fn rule_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "MO",
        Weekday::Tuesday => "TU",
        Weekday::Wednesday => "WE",
        Weekday::Thursday => "TH",
        Weekday::Friday => "FR",
        Weekday::Saturday => "SA",
        Weekday::Sunday => "SU",
    }
}

fn month(word: &str) -> Option<i8> {
    const NAMES: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    let word = if word == "sept" { "sep" } else { word };
    let index = NAMES
        .iter()
        .position(|name| word == *name || (word.len() == 3 && name.starts_with(word)))?;
    Some(index as i8 + 1)
}

/// `4`, `4th`
fn day_number(word: &str) -> Option<i8> {
    let digits = ["st", "nd", "rd", "th"]
        .iter()
        .find_map(|suffix| word.strip_suffix(suffix))
        .unwrap_or(word);
    digits.parse().ok().filter(|day| (1..=31).contains(day))
}

/// Whether this is a time on its own, unlike a plain number.
fn is_clear_time(word: &str) -> bool {
    word.parse::<u32>().is_err() && clock(word).is_some()
}

/// `14`, `14:00`, `2pm`, `2:30pm`, `noon`
fn clock(word: &str) -> Option<Time> {
    if word == "noon" {
        return Some(time(12, 0, 0, 0));
    }
    let (digits, afternoon) = if let Some(digits) = word.strip_suffix("am") {
        (digits, Some(false))
    } else if let Some(digits) = word.strip_suffix("pm") {
        (digits, Some(true))
    } else {
        (word, None)
    };
    let (hour, minute) = match digits.split_once(':') {
        Some((hour, minute)) if minute.len() == 2 => (hour, number(minute)?),
        Some(_) => return None,
        None => (digits, 0),
    };
    let mut hour = number(hour)?;
    if let Some(afternoon) = afternoon {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + if afternoon { 12 } else { 0 };
    }
    Time::new(hour, minute, 0, 0).ok()
}

/// One or two digits. Plain `parse` would also take "+5" and "-5".
fn number(digits: &str) -> Option<i8> {
    let valid = matches!(digits.len(), 1 | 2) && digits.bytes().all(|b| b.is_ascii_digit());
    valid.then(|| digits.parse().ok()).flatten()
}

/// The start and the length in minutes. An end before the start is the next
/// day, as in `22:00-01:00`.
fn time_range(start: &str, end: &str) -> Option<(Time, Option<u32>)> {
    let end_time = clock(end)?;
    let mut start_time = clock(start)?;
    let suffix = &end[end.len().saturating_sub(2)..];
    if matches!(suffix, "am" | "pm") && start.parse::<u32>().is_ok() {
        // In "2-3pm" both are afternoon, but "11-1pm" starts in the morning.
        start_time = clock(&format!("{start}{suffix}"))
            .filter(|start| *start < end_time)
            .or_else(|| clock(start))?;
    }
    let minutes = |t: Time| i32::from(t.hour()) * 60 + i32::from(t.minute());
    let length = (minutes(end_time) - minutes(start_time)).rem_euclid(24 * 60);
    (length > 0).then_some((start_time, Some(length as u32)))
}

/// A length in minutes from one joined word, such as `1hour15min`.
fn length(word: &str) -> Option<u32> {
    let mut rest = word;
    let mut minutes = 0.0;
    let mut last_was_hours = false;
    while !rest.is_empty() {
        let digits = rest
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(rest.len());
        let count: f64 = rest[..digits].parse().ok()?;
        rest = &rest[digits..];
        let letters = rest
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(rest.len());
        match &rest[..letters] {
            "h" | "hr" | "hrs" | "hour" | "hours" => {
                minutes += count * 60.0;
                last_was_hours = true;
            }
            "m" | "min" | "mins" | "minute" | "minutes" => {
                minutes += count;
                last_was_hours = false;
            }
            // The 30 in "1h30".
            "" if last_was_hours => minutes += count,
            _ => return None,
        }
        rest = &rest[letters..];
    }
    let minutes = minutes.round();
    // More than a week is a typo, not a plan.
    (1.0..=7.0 * 24.0 * 60.0)
        .contains(&minutes)
        .then_some(minutes as u32)
}
