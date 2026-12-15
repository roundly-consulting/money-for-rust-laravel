//! A five-field cron expression evaluated in a timezone. Laravel Rust's scheduler runs in UTC,
//! and `money.exchange.refresh` follows the ECB's local publishing time (`Europe/Berlin`)
//! across daylight saving, so the refresh task runs every minute and this matcher filters it.

use laravel::time::ZonedDateTime;

use crate::error::{InvalidConfiguration, MoneyError};

/// A parsed `minute hour day-of-month month day-of-week` expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cron {
    minutes: Vec<bool>,
    hours: Vec<bool>,
    days: Vec<bool>,
    months: Vec<bool>,
    weekdays: Vec<bool>,
    days_restricted: bool,
    weekdays_restricted: bool,
}

const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];
const WEEKDAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];

impl Cron {
    /// Parses `expression`; anything but five valid fields is a configuration error.
    pub(crate) fn parse(expression: &str) -> Result<Self, MoneyError> {
        let invalid = || {
            InvalidConfiguration::invalid(
                "money.exchange.refresh.cron",
                format!("[{expression}] is not a five-field cron expression"),
            )
        };
        let fields: Vec<&str> = expression.split_whitespace().collect();
        let [minute, hour, day, month, weekday] = fields.as_slice() else {
            return Err(invalid());
        };
        let mut weekdays = field(weekday, 0, 7, &WEEKDAYS, 0).ok_or_else(invalid)?;
        // 7 is Sunday too.
        if weekdays.get(7).copied().unwrap_or(false)
            && let Some(sunday) = weekdays.get_mut(0)
        {
            *sunday = true;
        }
        Ok(Self {
            minutes: field(minute, 0, 59, &[], 0).ok_or_else(invalid)?,
            hours: field(hour, 0, 23, &[], 0).ok_or_else(invalid)?,
            days: field(day, 1, 31, &[], 0).ok_or_else(invalid)?,
            months: field(month, 1, 12, &MONTHS, 1).ok_or_else(invalid)?,
            weekdays,
            days_restricted: *day != "*" && *day != "?",
            weekdays_restricted: *weekday != "*" && *weekday != "?",
        })
    }

    /// The latest minute at or before `now` the expression matches, looking back at most
    /// `within` minutes: the occurrence a tick checked late still belongs to.
    pub(crate) fn latest(&self, now: &ZonedDateTime, within: i64) -> Option<ZonedDateTime> {
        // `matches` reads the minute and coarser fields only, so seconds don't matter.
        (0..=within)
            .filter_map(|back| now.checked_sub(laravel::time::ToSpan::minutes(back)).ok())
            .find(|time| self.matches(time))
    }

    /// Whether the expression matches `time`'s minute.
    pub(crate) fn matches(&self, time: &ZonedDateTime) -> bool {
        let at = |values: &[bool], value: i8| {
            usize::try_from(value)
                .ok()
                .and_then(|index| values.get(index))
                .copied()
                .unwrap_or(false)
        };
        let day = at(&self.days, time.day());
        let weekday = at(&self.weekdays, time.weekday().to_sunday_zero_offset());
        // Standard cron: when both day fields are restricted, either may match.
        let day_matches = match (self.days_restricted, self.weekdays_restricted) {
            (true, true) => day || weekday,
            (true, false) => day,
            (false, true) => weekday,
            (false, false) => true,
        };
        at(&self.minutes, time.minute())
            && at(&self.hours, time.hour())
            && at(&self.months, time.month())
            && day_matches
    }
}

/// The values `field` selects within `min..=max`, as flags indexed by value.
fn field(field: &str, min: u32, max: u32, names: &[&str], name_base: u32) -> Option<Vec<bool>> {
    let mut selected = vec![false; usize::try_from(max).ok()? + 1];
    for part in field.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((range, step)) => (range, step.parse::<u32>().ok().filter(|step| *step > 0)?),
            None => (part, 1),
        };
        let value = |text: &str| -> Option<u32> {
            let upper = text.to_ascii_uppercase();
            let position = names.iter().position(|candidate| *candidate == upper);
            let value = match position {
                Some(position) => u32::try_from(position).ok()? + name_base,
                None => text.parse().ok()?,
            };
            (min..=max).contains(&value).then_some(value)
        };
        let (start, end) = match range {
            "*" | "?" => (min, max),
            _ => {
                if let Some((start, end)) = range.split_once('-') {
                    (value(start)?, value(end)?)
                } else {
                    let start = value(range)?;
                    (start, if part.contains('/') { max } else { start })
                }
            }
        };
        if start > end {
            return None;
        }
        let mut current = Some(start);
        while let Some(value) = current.filter(|value| *value <= end) {
            *selected.get_mut(usize::try_from(value).ok()?)? = true;
            // A step past `u32::MAX` ends the walk instead of overflowing.
            current = value.checked_add(step);
        }
    }
    Some(selected)
}

#[cfg(test)]
mod tests {
    use laravel::time::civil::date;

    use super::*;

    fn at(year: i16, month: i8, day: i8, hour: i8, minute: i8) -> ZonedDateTime {
        date(year, month, day)
            .at(hour, minute, 0, 0)
            .in_tz("Europe/Berlin")
            .unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn weekday_afternoons_match() {
        let cron = Cron::parse("30 16 * * 1-5").unwrap_or_else(|error| panic!("{error}"));
        assert!(cron.matches(&at(2026, 9, 25, 16, 30)));
        assert!(!cron.matches(&at(2026, 9, 26, 16, 30)));
        assert!(!cron.matches(&at(2026, 9, 25, 16, 31)));
    }

    #[test]
    fn lists_steps_names_and_sunday_seven() {
        let cron = Cron::parse("*/15 8-10 1,15 JAN-MAR SUN").unwrap_or_else(|error| panic!("{error}"));
        assert!(cron.matches(&at(2026, 2, 15, 9, 45)));
        assert!(cron.matches(&at(2026, 2, 1, 8, 0)));
        assert!(!cron.matches(&at(2026, 4, 1, 8, 0)));
        assert!(
            Cron::parse("0 0 * * 7")
                .unwrap_or_else(|error| panic!("{error}"))
                .matches(&at(2026, 9, 27, 0, 0))
        );
        assert!(
            Cron::parse("5/20 * * * *")
                .unwrap_or_else(|error| panic!("{error}"))
                .matches(&at(2026, 9, 27, 0, 45))
        );
    }

    #[test]
    fn a_huge_step_selects_only_its_start() {
        let cron = Cron::parse("5/4294967295 * * * *").unwrap_or_else(|error| panic!("{error}"));
        assert!(cron.matches(&at(2026, 9, 27, 0, 5)));
        assert!(!cron.matches(&at(2026, 9, 27, 0, 0)));
        assert!(!cron.matches(&at(2026, 9, 27, 0, 4)));
    }

    #[test]
    fn malformed_expressions_are_refused() {
        for expression in [
            "",
            "* * * *",
            "60 * * * *",
            "* * * * MON-",
            "*/0 * * * *",
            "5-1 * * * *",
            "a b c d e",
        ] {
            assert!(Cron::parse(expression).is_err(), "{expression}");
        }
    }
}
