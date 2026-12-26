//! Whether a constant text parses as a `java.time` value, by the ISO formats of the JDK. A
//! validator accepts a little more than the JDK does where the rules are intricate (leap seconds,
//! the zone of a zoned date), so it never reports a text that parses.
use std::sync::LazyLock;
use ward_analysis_engine::domain::regex::Builtin;

/// The cycles of the Gregorian calendar that decide a leap year.
const LEAP_YEAR_INTERVAL: i64 = 4;
const CENTURY_YEARS: i64 = 100;
const GREGORIAN_CYCLE_YEARS: i64 = 400;
/// The days of the months.
const LEAP_FEBRUARY_DAYS: u32 = 29;
const FEBRUARY_DAYS: u32 = 28;
const SHORT_MONTH_DAYS: u32 = 30;
const LONG_MONTH_DAYS: u32 = 31;
/// The months of a year.
const MONTHS_PER_YEAR: u32 = 12;
/// The hour and the second an instant may have: 24 and the leap second 60.
const LENIENT_MAX_HOUR: u32 = 24;
const LENIENT_MAX_SECOND: u32 = 60;
/// The parts of a clock: hours and minutes, then optionally seconds.
const MIN_CLOCK_PARTS: usize = 2;
const MAX_CLOCK_PARTS: usize = 3;
/// The most parts of an offset: hours, minutes and seconds.
const MAX_OFFSET_PARTS: usize = 3;

const MAX_YEAR_DIGITS: usize = 10;
const MIN_YEAR_DIGITS: usize = 4;
const MAX_FRACTION_DIGITS: usize = 9;
const MAX_HOUR: u32 = 23;
const MAX_MINUTE: u32 = 59;
static DURATION: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new(
        "(?i)[-+]?P(?:[-+]?[0-9]+D)?(?:T(?:[-+]?[0-9]+H)?(?:[-+]?[0-9]+M)?(?:[-+]?[0-9]+(?:[.,][0-9]{0,9})?S)?)?",
    )
});
static PERIOD: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("(?i)[-+]?P(?:[-+]?[0-9]+Y)?(?:[-+]?[0-9]+M)?(?:[-+]?[0-9]+W)?(?:[-+]?[0-9]+D)?")
});

/// Whether `text` is accepted by `parse` of the `java.time` type named `kind`; an unknown kind
/// accepts everything.
#[must_use]
pub fn accepts(kind: &str, text: &str) -> bool {
    match kind {
        "java.time.Instant" => instant(text),
        "java.time.LocalDate" => date(text),
        "java.time.LocalTime" => time(text, false),
        "java.time.LocalDateTime" => date_time(text),
        "java.time.OffsetDateTime" => offset_date_time(text),
        "java.time.ZonedDateTime" => zoned_date_time(text),
        "java.time.OffsetTime" => offset_time(text),
        _ => accepts_field(kind, text),
    }
}

fn accepts_field(kind: &str, text: &str) -> bool {
    match kind {
        "java.time.Year" => year(text),
        "java.time.YearMonth" => year_month(text),
        "java.time.MonthDay" => month_day(text),
        "java.time.Duration" => duration(text),
        "java.time.Period" => period(text),
        _ => true,
    }
}

fn digits(text: &str, width: usize) -> Option<u32> {
    (text.len() == width && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn year_of(text: &str) -> Option<i64> {
    let body = text.strip_prefix(['+', '-']).unwrap_or(text);
    let plain = (MIN_YEAR_DIGITS..=MAX_YEAR_DIGITS).contains(&body.len())
        && body.bytes().all(|b| b.is_ascii_digit());
    let value: i64 = body.parse().ok().filter(|_| plain)?;
    Some(if text.starts_with('-') { -value } else { value })
}

fn is_leap(year: i64) -> bool {
    year % LEAP_YEAR_INTERVAL == 0 && (year % CENTURY_YEARS != 0 || year % GREGORIAN_CYCLE_YEARS == 0)
}

fn month_length(year: Option<i64>, month: u32) -> u32 {
    match month {
        2 if year.is_none_or(is_leap) => LEAP_FEBRUARY_DAYS,
        2 => FEBRUARY_DAYS,
        4 | 6 | 9 | 11 => SHORT_MONTH_DAYS,
        _ => LONG_MONTH_DAYS,
    }
}

fn month_and_day(month: &str, day: &str, year: Option<i64>) -> bool {
    match (digits(month, 2), digits(day, 2)) {
        (Some(m), Some(d)) => (1..=MONTHS_PER_YEAR).contains(&m) && (1..=month_length(year, m)).contains(&d),
        _ => false,
    }
}

fn date(text: &str) -> bool {
    let start = usize::from(text.starts_with(['+', '-']));
    let parts: Vec<&str> = text[start..].split('-').collect();
    match parts.as_slice() {
        [year, month, day] => {
            let signed = format!("{}{year}", &text[..start]);
            year_of(&signed).is_some_and(|y| month_and_day(month, day, Some(y)))
        }
        _ => false,
    }
}

fn year(text: &str) -> bool {
    year_of(text).is_some()
}

fn year_month(text: &str) -> bool {
    text.rsplit_once('-').is_some_and(|(y, month)| {
        year_of(y).is_some() && digits(month, 2).is_some_and(|m| (1..=MONTHS_PER_YEAR).contains(&m))
    })
}

fn month_day(text: &str) -> bool {
    text.strip_prefix("--")
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(month, day)| month_and_day(month, day, None))
}

/// `HH:mm`, then optionally `:ss` and a fraction of up to nine digits. `lenient` accepts the hour
/// 24 and the second 60 that an instant may have, and demands the seconds.
fn time(text: &str, lenient: bool) -> bool {
    let (clock, fraction) = match text.split_once('.') {
        Some((clock, fraction)) => (clock, Some(fraction)),
        None => (text, None),
    };
    let parts: Vec<&str> = clock.split(':').collect();
    let fraction_ok = fraction.is_none_or(|f| {
        f.len() <= MAX_FRACTION_DIGITS && f.bytes().all(|b| b.is_ascii_digit())
    });
    let seconds = parts.get(2).copied();
    let needs_seconds = lenient && seconds.is_none();
    let fraction_needs_seconds = fraction.is_some() && seconds.is_none();
    fraction_ok && !needs_seconds && !fraction_needs_seconds && clock_ok(&parts, lenient)
}

fn clock_ok(parts: &[&str], lenient: bool) -> bool {
    let limit = |value: Option<&&str>, max: u32| {
        value.is_none_or(|part| digits(part, 2).is_some_and(|n| n <= max))
    };
    let (hour, second) = if lenient { (LENIENT_MAX_HOUR, LENIENT_MAX_SECOND) } else { (MAX_HOUR, MAX_MINUTE) };
    (MIN_CLOCK_PARTS..=MAX_CLOCK_PARTS).contains(&parts.len())
        && limit(parts.first(), hour)
        && limit(parts.get(1), MAX_MINUTE)
        && limit(parts.get(2), second)
}

fn split_at_t(text: &str) -> Option<(&str, &str)> {
    let at = text.find(['T', 't'])?;
    Some((&text[..at], &text[at + 1..]))
}

fn date_time(text: &str) -> bool {
    split_at_t(text).is_some_and(|(day, clock)| date(day) && time(clock, false))
}

/// Splits `clock+01:00` or `clock Z` into the clock and an accepted offset.
fn split_offset(text: &str) -> Option<(&str, &str)> {
    let at = text.rfind(['Z', 'z', '+', '-'])?;
    offset(&text[at..]).then(|| (&text[..at], &text[at..]))
}

fn offset(text: &str) -> bool {
    if text.eq_ignore_ascii_case("z") {
        return true;
    }
    let Some(rest) = text.strip_prefix(['+', '-']) else {
        return false;
    };
    let parts: Vec<&str> = rest.split(':').collect();
    (1..=MAX_OFFSET_PARTS).contains(&parts.len()) && parts.iter().all(|part| digits(part, 2).is_some())
}

fn instant(text: &str) -> bool {
    split_at_t(text).is_some_and(|(day, rest)| {
        date(day) && split_offset(rest).is_some_and(|(clock, _)| time(clock, true))
    })
}

fn offset_date_time(text: &str) -> bool {
    split_at_t(text).is_some_and(|(day, rest)| {
        date(day) && split_offset(rest).is_some_and(|(clock, _)| time(clock, false))
    })
}

fn zoned_date_time(text: &str) -> bool {
    let without_zone = text.find('[').map_or(text, |at| &text[..at]);
    offset_date_time(without_zone)
}

fn offset_time(text: &str) -> bool {
    split_offset(text).is_some_and(|(clock, _)| time(clock, false))
}

fn duration(text: &str) -> bool {
    let body = text.trim_start_matches(['+', '-']);
    let has_part = body.len() > 1 && !body.eq_ignore_ascii_case("pt");
    has_part && DURATION.is_whole_match(text)
}

fn period(text: &str) -> bool {
    let body = text.trim_start_matches(['+', '-']);
    body.len() > 1 && PERIOD.is_whole_match(text)
}
