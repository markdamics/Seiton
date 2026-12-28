//! Finds free time in a day.

use jiff::{SignedDuration, Timestamp, ToSpan, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};

use crate::{Result, Settings};

/// Suggested starts are rounded up to this many minutes.
const ROUND_TO_MINUTES: i64 = 5;
/// Distance between suggestions inside one free period.
const SUGGESTION_STEP: SignedDuration = SignedDuration::from_hours(1);

/// A stretch of time, from `start` up to but not including `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Interval {
    pub start: Timestamp,
    pub end: Timestamp,
}

impl Interval {
    pub fn from_minutes(start: Timestamp, minutes: u32) -> Self {
        let length = SignedDuration::from_mins(minutes.into());
        Self {
            start,
            end: start.checked_add(length).unwrap_or(Timestamp::MAX),
        }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        // An event without length still has to show up on its day.
        self.start == other.start || (self.start < other.end && other.start < self.end)
    }

    pub fn length(&self) -> SignedDuration {
        self.end.duration_since(self.start)
    }
}

/// The part of `day` that is open for planning.
pub fn planning_day(day: Date, tz: &TimeZone, settings: &Settings) -> Result<Interval> {
    let last_day = if settings.day_end > settings.day_start {
        day
    } else {
        day.checked_add(1.day())?
    };
    Ok(Interval {
        start: day
            .to_datetime(settings.day_start)
            .to_zoned_datetime(tz.clone())?
            .timestamp(),
        end: last_day
            .to_datetime(settings.day_end)
            .to_zoned_datetime(tz.clone())?
            .timestamp(),
    })
}

/// What is left of `within` after taking out everything in `busy`, in order.
/// `busy` may overlap and be in any order.
pub fn free_time(within: Interval, busy: &[Interval]) -> Vec<Interval> {
    let mut busy = busy.to_vec();
    busy.sort_by_key(|b| b.start);
    let mut free = Vec::new();
    let mut start = within.start;
    for b in busy {
        let end = b.start.min(within.end);
        if start < end {
            free.push(Interval { start, end });
        }
        start = start.max(b.end);
    }
    if start < within.end {
        free.push(Interval {
            start,
            end: within.end,
        });
    }
    free
}

/// Up to `limit` starts where `minutes` fit into `free`, none before `after`.
///
/// Each free period offers its beginning, then one start every hour.
pub fn suggest_starts(
    free: &[Interval],
    minutes: u32,
    after: Timestamp,
    limit: usize,
) -> Vec<Timestamp> {
    let length = SignedDuration::from_mins(minutes.into());
    free.iter()
        .flat_map(|slot| {
            let first = round_up(slot.start.max(after));
            let last = slot.end - length;
            std::iter::successors(Some(first), |start| Some(*start + SUGGESTION_STEP))
                .take_while(move |start| *start <= last)
        })
        .take(limit)
        .collect()
}

fn round_up(at: Timestamp) -> Timestamp {
    let step = ROUND_TO_MINUTES * 60;
    let seconds = at.as_second() + i64::from(at.subsec_nanosecond() > 0);
    let rounded = (seconds + step - 1).div_euclid(step) * step;
    // This can only fail at the very end of representable time.
    Timestamp::from_second(rounded).unwrap_or(at)
}
