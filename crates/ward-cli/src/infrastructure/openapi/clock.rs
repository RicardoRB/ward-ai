//! The system clock, as a UTC calendar date.

use crate::application::openapi::Clock;
use std::time::{SystemTime, UNIX_EPOCH};
use ward_lang_openapi::domain::breaking::CivilDate;

const SECONDS_PER_DAY: u64 = 86_400;
const MONTHS_PER_YEAR: i64 = 12;
const MARCH: i64 = 3;
/// A leap year comes every four years, except centuries that are not a multiple of 400.
const LEAP_YEAR_CYCLE: i64 = 4;
/// Years of one era of the civil calendar, after which the days of the weeks and months repeat.
const YEARS_PER_ERA: i64 = 400;
const DAYS_PER_COMMON_YEAR: i64 = 365;
const DAYS_PER_FOUR_YEARS: i64 = 1460;
const DAYS_PER_CENTURY: i64 = 36_524;
const DAYS_PER_ERA: i64 = 146_097;
/// Days from 0000-03-01 to 1970-01-01, the shift between the era count and the epoch.
const DAYS_FROM_ERA_START_TO_EPOCH: i64 = 719_468;
/// In a year that starts in March, the days of five months and the months in that group.
const DAYS_PER_FIVE_MONTHS: i64 = 153;
const MONTHS_PER_FIVE_MONTH_GROUP: i64 = 5;

pub struct SystemClock;

impl Clock for SystemClock {
    fn today(&self) -> Option<CivilDate> {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
        from_days(i64::try_from(seconds / SECONDS_PER_DAY).unwrap_or(0))
    }
}

/// The calendar date `days` after 1970-01-01 (the proleptic Gregorian civil-from-days algorithm).
fn from_days(days: i64) -> Option<CivilDate> {
    let shifted = days + DAYS_FROM_ERA_START_TO_EPOCH;
    let era = shifted.div_euclid(DAYS_PER_ERA);
    let day_of_era = shifted.rem_euclid(DAYS_PER_ERA);
    let year_of_era = (day_of_era - day_of_era / DAYS_PER_FOUR_YEARS + day_of_era / DAYS_PER_CENTURY - day_of_era / (DAYS_PER_ERA - 1)) / DAYS_PER_COMMON_YEAR;
    let day_of_year = day_of_era - (DAYS_PER_COMMON_YEAR * year_of_era + year_of_era / LEAP_YEAR_CYCLE - year_of_era / 100);
    let month_index = (MONTHS_PER_FIVE_MONTH_GROUP * day_of_year + 2) / DAYS_PER_FIVE_MONTHS;
    let day = day_of_year - (DAYS_PER_FIVE_MONTHS * month_index + 2) / MONTHS_PER_FIVE_MONTH_GROUP + 1;
    let month = if month_index < 10 { month_index + MARCH } else { month_index + MARCH - MONTHS_PER_YEAR };
    let year = year_of_era + era * YEARS_PER_ERA + i64::from(month <= 2);
    CivilDate::new(i32::try_from(year).ok()?, u8::try_from(month).ok()?, u8::try_from(day).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_since_the_epoch_are_calendar_dates() {
        assert_eq!(from_days(0).map(|day| day.to_string()), Some("1970-01-01".to_owned()));
        assert_eq!(from_days(11_016).map(|day| day.to_string()), Some("2000-02-29".to_owned()));
        assert_eq!(from_days(20_427).map(|day| day.to_string()), Some("2025-12-05".to_owned()));
        assert_eq!(from_days(-1).map(|day| day.to_string()), Some("1969-12-31".to_owned()));
    }

    #[test]
    fn today_is_after_the_epoch() {
        assert!(SystemClock.today() > from_days(20_000));
    }
}
