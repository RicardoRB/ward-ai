//! The numbers of the proleptic Gregorian calendar and of the text `yyyy-MM-ddTHH:mm:ss` that the
//! learning store and the update-check cache read and write.

use std::ops::Range;

pub const SECONDS_PER_MINUTE: u64 = 60;
pub const SECONDS_PER_HOUR: u64 = 3600;
pub const SECONDS_PER_DAY: u64 = 86_400;
pub const NANOS_PER_MILLI: u32 = 1_000_000;
pub const NANOS_PER_MICRO: u32 = 1000;
pub const MONTHS_PER_YEAR: u64 = 12;
pub const MOST_DAYS_IN_A_MONTH: u64 = 31;
/// The year of the Unix epoch.
pub const EPOCH_YEAR: u64 = 1970;
pub const MARCH: u64 = 3;
/// A leap year comes every four years, except centuries that are not a multiple of 400.
pub const LEAP_YEAR_CYCLE: u64 = 4;
/// Years of one era of the civil calendar, after which the days of the weeks and months repeat.
pub const YEARS_PER_ERA: u64 = 400;
pub const DAYS_PER_COMMON_YEAR: u64 = 365;
pub const DAYS_PER_FOUR_YEARS: u64 = 1460;
pub const DAYS_PER_CENTURY: u64 = 36_524;
pub const DAYS_PER_ERA: u64 = 146_097;
/// Days from 0000-03-01 to 1970-01-01, the shift between the era count and the epoch.
pub const DAYS_FROM_ERA_START_TO_EPOCH: u64 = 719_468;
/// In a year that starts in March, the days of five months and the months in that group.
pub const DAYS_PER_FIVE_MONTHS: u64 = 153;
pub const MONTHS_PER_FIVE_MONTH_GROUP: u64 = 5;

/// Where each number of `yyyy-MM-ddTHH:mm:ss` sits in the text.
pub const YEAR_FIELD: Range<usize> = 0..4;
pub const MONTH_FIELD: Range<usize> = 5..7;
pub const DAY_FIELD: Range<usize> = 8..10;
pub const HOUR_FIELD: Range<usize> = 11..13;
pub const MINUTE_FIELD: Range<usize> = 14..16;
pub const SECOND_FIELD: Range<usize> = 17..19;

/// The proleptic Gregorian date of a day count since 1970-01-01 (Howard Hinnant's algorithm).
pub fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let shifted = days + DAYS_FROM_ERA_START_TO_EPOCH;
    let era = shifted / DAYS_PER_ERA;
    let day_of_era = shifted % DAYS_PER_ERA;
    let year_of_era = (day_of_era - day_of_era / DAYS_PER_FOUR_YEARS + day_of_era / DAYS_PER_CENTURY - day_of_era / (DAYS_PER_ERA - 1)) / DAYS_PER_COMMON_YEAR;
    let day_of_year = day_of_era - (DAYS_PER_COMMON_YEAR * year_of_era + year_of_era / LEAP_YEAR_CYCLE - year_of_era / 100);
    let month_index = (MONTHS_PER_FIVE_MONTH_GROUP * day_of_year + 2) / DAYS_PER_FIVE_MONTHS;
    let day = day_of_year - (DAYS_PER_FIVE_MONTHS * month_index + 2) / MONTHS_PER_FIVE_MONTH_GROUP + 1;
    let month = if month_index < 10 { month_index + MARCH } else { month_index + MARCH - MONTHS_PER_YEAR };
    let year = year_of_era + era * YEARS_PER_ERA + u64::from(month <= 2);
    (year, month, day)
}
