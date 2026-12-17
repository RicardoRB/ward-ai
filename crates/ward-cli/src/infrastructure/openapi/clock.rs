//! The system clock, as a UTC calendar date.

use crate::application::openapi::Clock;
use std::time::{SystemTime, UNIX_EPOCH};
use ward_lang_openapi::domain::breaking::CivilDate;

const SECONDS_PER_DAY: u64 = 86_400;

pub struct SystemClock;

impl Clock for SystemClock {
    fn today(&self) -> Option<CivilDate> {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
        from_days(i64::try_from(seconds / SECONDS_PER_DAY).unwrap_or(0))
    }
}

/// The calendar date `days` after 1970-01-01 (the proleptic Gregorian civil-from-days algorithm).
fn from_days(days: i64) -> Option<CivilDate> {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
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
