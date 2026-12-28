//! Repeat rules, as used by iCalendar (RFC 5545).
//!
//! Rules are expanded on the wall clock, without a time zone, and each result
//! is placed in the event's time zone afterwards. That is what keeps a 09:00
//! class at 09:00 all year. It also means jiff is the only source of time zone
//! data, although the `rrule` crate brings its own.

use std::{fmt, str::FromStr};

use jiff::{
    Timestamp,
    civil::{Date, DateTime, Time, time},
    tz::TimeZone,
};
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Unchecked")]
pub struct Recurrence {
    /// The value of an `RRULE`, such as `FREQ=WEEKLY;BYDAY=MO`.
    rule: String,
    /// Cancelled occurrences, by local start.
    pub except: Vec<DateTime>,
}

/// Makes sure that rules read from JSON are checked like any other.
#[derive(Deserialize)]
struct Unchecked {
    rule: String,
    #[serde(default)]
    except: Vec<DateTime>,
}

impl TryFrom<Unchecked> for Recurrence {
    type Error = Error;

    fn try_from(unchecked: Unchecked) -> Result<Self> {
        Ok(Self {
            except: unchecked.except,
            ..Self::new(&unchecked.rule)?
        })
    }
}

impl Recurrence {
    pub fn new(rule: &str) -> Result<Self> {
        let rule = rule.trim();
        let recurrence = Self {
            rule: rule.strip_prefix("RRULE:").unwrap_or(rule).to_uppercase(),
            except: Vec::new(),
        };
        // A stray line break could smuggle a second property into the rule.
        if recurrence.rule.contains(['\n', '\r']) {
            return Err(Error::InvalidRule("line break in rule".into()));
        }
        // Any start will do to check the rule. Going through one that never
        // matches, such as 30 February, is slow, so refuse it only once here.
        let some_start = jiff::civil::datetime(2000, 1, 1, 0, 0, 0, 0);
        let (local_rule, until) = recurrence.rule_with_local_until(&TimeZone::UTC)?;
        let some_start = until.map_or(some_start, |until| until.min(some_start));
        let mut matches = matches(&local_rule, some_start)?;
        if until.is_none() && matches.next().is_none() {
            return Err(Error::InvalidRule("it never happens".into()));
        }
        Ok(recurrence)
    }

    pub fn rule(&self) -> &str {
        &self.rule
    }

    /// For rules from our own database, which were checked before.
    pub(crate) fn from_stored(rule: String, except: Vec<DateTime>) -> Self {
        Self { rule, except }
    }

    /// Local starts in order, from `first` on. Cancelled ones are left out.
    ///
    /// `tz` is only used for rules that end at an exact time.
    pub fn starts(
        &self,
        first: DateTime,
        tz: &TimeZone,
    ) -> Result<impl Iterator<Item = DateTime> + use<>> {
        let except = self.except.clone();
        Ok(self
            .all_starts(first, tz)?
            .filter(move |start| !except.contains(start)))
    }

    /// Like [`starts`](Self::starts), including the cancelled ones.
    fn all_starts(
        &self,
        first: DateTime,
        tz: &TimeZone,
    ) -> Result<impl Iterator<Item = DateTime> + use<>> {
        let (rule, until) = self.rule_with_local_until(tz)?;
        // The crate calls this an error. One odd event should not break the
        // whole calendar, so let it happen once instead.
        if until.is_some_and(|until| until < first) {
            return Ok(Some(first).into_iter().chain(None.into_iter().flatten()));
        }
        let mut starts = matches(&rule, first)?.peekable();
        // The first date always counts, even when it doesn't match the rule.
        let extra = (starts.peek() != Some(&first)).then_some(first);
        Ok(extra.into_iter().chain(Some(starts).into_iter().flatten()))
    }

    /// Moves on to the first start after both `current` and `now`, and returns
    /// it with the rule that applies from there. `None` means it was the last.
    pub fn advance(
        &self,
        current: DateTime,
        now: DateTime,
        tz: &TimeZone,
    ) -> Result<Option<(DateTime, Self)>> {
        let next = self
            .all_starts(current, tz)?
            .enumerate()
            .find(|(_, start)| *start > current && *start > now && !self.except.contains(start));
        let Some((passed, start)) = next else {
            return Ok(None);
        };
        // `COUNT` counts from the first start, so take off the ones passed.
        let parts = self
            .parts()
            .map(|(key, value)| match value.parse::<usize>() {
                Ok(count) if key == "COUNT" => format!("COUNT={}", count.saturating_sub(passed)),
                _ => format!("{key}={value}"),
            });
        let rule = parts.collect::<Vec<_>>().join(";");
        let except = self.except.iter().copied().filter(|e| *e > start).collect();
        Ok(Some((start, Self { rule, except })))
    }

    fn parts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.rule
            .split(';')
            .filter(|part| !part.is_empty())
            .map(|part| part.split_once('=').unwrap_or((part, "")))
    }

    /// `UNTIL` may be a date, a local time or an exact time in UTC. The rule is
    /// expanded in local time, so bring all three to that.
    fn rule_with_local_until(&self, tz: &TimeZone) -> Result<(String, Option<DateTime>)> {
        let mut found = None;
        let mut parts = Vec::new();
        for (key, value) in self.parts() {
            if key != "UNTIL" {
                parts.push(format!("{key}={value}"));
                continue;
            }
            let until = if let Some(utc) = value.strip_suffix('Z') {
                let utc = DateTime::strptime("%Y%m%dT%H%M%S", utc)?;
                tz.to_datetime(utc.to_zoned_datetime(TimeZone::UTC)?.timestamp())
            } else if value.contains('T') {
                DateTime::strptime("%Y%m%dT%H%M%S", value)?
            } else {
                Date::strptime("%Y%m%d", value)?.to_datetime(END_OF_DAY)
            };
            found = Some(until);
            parts.push(format!("UNTIL={}", until.strftime("%Y%m%dT%H%M%SZ")));
        }
        Ok((parts.join(";"), found))
    }
}

/// The starts that match the rule itself. `UNTIL` must be in local time.
fn matches(rule: &str, first: DateTime) -> Result<impl Iterator<Item = DateTime> + use<>> {
    // Calling local time "UTC" makes the crate do plain calendar math.
    let first = first.strftime("%Y%m%dT%H%M%SZ");
    let set = rrule::RRuleSet::from_str(&format!("DTSTART:{first}\nRRULE:{rule}"))
        .map_err(|e| Error::InvalidRule(e.to_string()))?
        .limit();
    Ok(set.into_iter().take(MAX_STARTS).filter_map(|start| {
        let start = Timestamp::from_second(start.timestamp()).ok()?;
        Some(TimeZone::UTC.to_datetime(start))
    }))
}

/// Rules can come from other people's calendars, so a rule like "every second"
/// must not keep the app busy. This is still over 250 years of a daily event.
const MAX_STARTS: usize = 100_000;

const END_OF_DAY: Time = time(23, 59, 59, 0);

impl fmt::Display for Recurrence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.rule)
    }
}
