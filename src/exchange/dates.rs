//! Rate dates are calendar days. "Today" is read in the exchange timezone; a requested day is
//! in the future only once no timezone on earth has begun it yet (UTC+14), because Laravel
//! Rust has no caller timezone to read it in.

use std::time::SystemTime;

use laravel::context::Context;
use laravel::time::civil::Date;
use laravel::time::tz::{Offset, TimeZone};
use laravel::time::{Span, Timestamp};

use crate::error::{InvalidConfiguration, MoneyError};

/// The current instant: the application's clock (which tests can move), else the system's.
pub(crate) fn now() -> Timestamp {
    if Context::current().is_some() {
        laravel::now().timestamp()
    } else {
        Timestamp::try_from(SystemTime::now()).unwrap_or(Timestamp::UNIX_EPOCH)
    }
}

/// The timezone named `name`.
pub(crate) fn zone(name: &str) -> Result<TimeZone, MoneyError> {
    TimeZone::get(name).map_err(|_| {
        InvalidConfiguration::invalid("money.exchange.timezone", format!("[{name}] is not a known timezone"))
    })
}

/// Today in `timezone`.
pub(crate) fn today_in(timezone: &str) -> Result<Date, MoneyError> {
    Ok(now().to_zoned_datetime(zone(timezone)?).date())
}

/// Whether no timezone has begun `date` yet.
pub(crate) fn is_future(date: Date) -> bool {
    date > now().to_zoned_datetime(TimeZone::fixed(Offset::constant(14))).date()
}

/// `date` minus `days` days, clamped at the earliest date (any count: PHP's `subDays()` takes
/// every integer, where a span beyond jiff's range would panic).
pub(crate) fn days_before(date: Date, days: i64) -> Date {
    Span::new()
        .try_days(days)
        .ok()
        .and_then(|span| date.checked_sub(span).ok())
        .unwrap_or(Date::MIN)
}

/// `Y-m-d`.
pub(crate) fn format(date: Date) -> String {
    date.to_string()
}

/// A strict `Y-m-d` date (`DateOption::parse`).
pub(crate) fn parse(value: &str) -> Option<Date> {
    let bytes = value.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(index, byte)| {
            if index == 4 || index == 7 {
                *byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        });
    if !shaped {
        return None;
    }
    value.parse().ok()
}
