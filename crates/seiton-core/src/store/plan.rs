//! The planner, applied to what is stored.

use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};

use super::Store;
use crate::{
    Error, EventTime, Interval, Result, TaskId,
    planner::{free_time, planning_day, suggest_starts},
};

/// How far ahead to look for free time before giving up.
const DAYS_AHEAD: i32 = 30;

impl Store {
    /// The free time on `day`, between the planning hours in the settings.
    ///
    /// Timed events and open tasks take up time; all-day ones don't.
    pub fn free_time(&self, day: Date, tz: &TimeZone) -> Result<Vec<Interval>> {
        self.free_time_without(None, day, tz)
    }

    /// Up to `limit` starts on `day` where `minutes` fit, none before `after`.
    pub fn suggest_starts(
        &self,
        day: Date,
        minutes: u32,
        after: Timestamp,
        limit: usize,
        tz: &TimeZone,
    ) -> Result<Vec<Timestamp>> {
        Ok(suggest_starts(
            &self.free_time(day, tz)?,
            minutes,
            after,
            limit,
        ))
    }

    /// The first time from `now` on when this task fits. If it is already
    /// planned, its current time counts as free.
    pub fn first_free_start(
        &self,
        id: TaskId,
        now: Timestamp,
        tz: &TimeZone,
    ) -> Result<Option<Timestamp>> {
        let task = self.task(id)?.ok_or(Error::TaskNotFound(id))?;
        let minutes = task.length(&self.settings()?);
        let today = tz.to_datetime(now).date();
        // Yesterday's planning hours may run past midnight.
        for offset in -1..=DAYS_AHEAD {
            let day = today.checked_add(offset.days())?;
            let free = self.free_time_without(Some(id), day, tz)?;
            if let Some(start) = suggest_starts(&free, minutes, now, 1).first() {
                return Ok(Some(*start));
            }
        }
        Ok(None)
    }

    /// Plans the task in the first free time. Returns when that is, or `None`
    /// if nothing is free and the task is unchanged.
    pub fn plan_task(
        &mut self,
        id: TaskId,
        now: Timestamp,
        tz: &TimeZone,
    ) -> Result<Option<Timestamp>> {
        let start = self.first_free_start(id, now, tz)?;
        if let Some(start) = start {
            let mut task = self.task(id)?.ok_or(Error::TaskNotFound(id))?;
            task.planned_at = Some(start);
            self.save_task(&task)?;
        }
        Ok(start)
    }

    fn free_time_without(
        &self,
        skip: Option<TaskId>,
        day: Date,
        tz: &TimeZone,
    ) -> Result<Vec<Interval>> {
        let settings = self.settings()?;
        let within = planning_day(day, tz, &settings)?;
        let mut busy = Vec::new();
        for occurrence in self.occurrences(within, tz)? {
            if matches!(occurrence.time, EventTime::Timed { .. }) {
                busy.push(occurrence.time.interval(tz)?);
            }
        }
        for task in self.planned_tasks(within, tz)? {
            if !task.is_done() && !task.is_all_day() && Some(task.id) != skip {
                busy.extend(task.interval(&settings, tz)?);
            }
        }
        Ok(free_time(within, &busy))
    }
}
