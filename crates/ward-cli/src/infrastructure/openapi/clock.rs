//! The system clock, as a UTC calendar date.

use crate::application::openapi::Clock;
use crate::domain::calendar::{civil_from_days, SECONDS_PER_DAY};
use std::time::{SystemTime, UNIX_EPOCH};
use ward_lang_openapi::domain::breaking::CivilDate;

pub struct SystemClock;

impl Clock for SystemClock {
    fn today(&self) -> Option<CivilDate> {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
        from_days(seconds / SECONDS_PER_DAY)
    }
}

/// The calendar date `days` after 1970-01-01.
fn from_days(days: u64) -> Option<CivilDate> {
    let (year, month, day) = civil_from_days(days);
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
    }

    #[test]
    fn today_is_after_the_epoch() {
        assert!(SystemClock.today() > from_days(20_000));
    }
}
