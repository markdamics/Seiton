//! Conversions between SQLite values and ours.

use std::collections::BTreeSet;

use jiff::{
    Timestamp,
    civil::DateTime,
    fmt::temporal::{DateTimeParser, DateTimePrinter},
    tz::TimeZone,
};
use rusqlite::{
    Row, ToSql,
    types::{Assign, FromSql, FromSqlError, FromSqlResult, ValueRef},
};

use crate::{CalendarId, DeviceId, EventId, ListId, MailId, Recurrence, Result, StepId, TaskId};

macro_rules! ids_as_text {
    ($($name:ident),*) => {$(
        impl ToSql for $name {
            fn to_sql(&self, to: Assign<'_>) -> rusqlite::Result<()> {
                self.to_string().to_sql(to)
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                value.as_str()?.parse().map_err(FromSqlError::other)
            }
        }
    )*};
}

ids_as_text!(
    CalendarId, ListId, TaskId, StepId, EventId, MailId, DeviceId
);

/// Rounds down, so a time is never stored as later than it was.
pub fn seconds(at: Timestamp) -> i64 {
    at.as_second() - i64::from(at.subsec_nanosecond() < 0)
}

pub fn timestamp(seconds: i64) -> Result<Timestamp> {
    Ok(Timestamp::from_second(seconds)?)
}

pub fn zone_to_text(tz: &TimeZone) -> Result<String> {
    Ok(DateTimePrinter::new().time_zone_to_string(tz)?)
}

pub fn zone_from_text(text: &str) -> Result<TimeZone> {
    Ok(DateTimeParser::new().parse_time_zone(text)?)
}

/// The values for `repeat_rule` and `repeat_except`.
pub fn repeat_to_columns(repeat: Option<&Recurrence>) -> Result<(Option<&str>, String)> {
    // In order, so that it is the same on every device.
    let except: BTreeSet<DateTime> = repeat.into_iter().flat_map(|r| r.except.clone()).collect();
    let except = serde_json::to_string(&except)?;
    Ok((repeat.map(Recurrence::rule), except))
}

pub fn repeat_from_row(row: &Row) -> Result<Option<Recurrence>> {
    let Some(rule) = row.get::<_, Option<String>>("repeat_rule")? else {
        return Ok(None);
    };
    let except = serde_json::from_str(&row.get::<_, String>("repeat_except")?)?;
    Ok(Some(Recurrence::from_stored(rule, except)))
}
