//! A calendar day without a time zone, enough for sunset dates.
use std::fmt;

/// The Gregorian leap rule: every fourth year, except centuries that are not a multiple of 400.
const LEAP_CYCLE: i32 = 4;
const CENTURY: i32 = 100;
const LEAP_CENTURY_CYCLE: i32 = 400;

const MONTHS: u8 = 12;
const FEBRUARY: u8 = 2;
const MAX_HOUR: u32 = 23;
const MAX_MINUTE_OR_SECOND: u32 = 59;
const MAX_OFFSET_HOUR: u32 = 18;
const MAX_FRACTION_DIGITS: usize = 9;
const YEAR_DIGITS: usize = 4;
const PAIR_DIGITS: usize = 2;
const DAYS: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// A year, month and day; days compare in calendar order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CivilDate {
    year: i32,
    month: u8,
    day: u8,
}

impl CivilDate {
    /// The day, or none when the month or the day does not exist.
    #[must_use]
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        let valid = (1..=MONTHS).contains(&month) && day >= 1 && day <= days_in(year, month);
        valid.then_some(Self { year, month, day })
    }

    /// The day of an ISO date `yyyy-mm-dd`, or none when the text is not one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut cursor = Cursor::new(text);
        let day = cursor.date()?;
        cursor.finished().then_some(day)
    }

    /// The day of an RFC 3339 date-time such as `2027-01-01T10:00:00Z`, or none.
    #[must_use]
    pub fn parse_date_time(text: &str) -> Option<Self> {
        let mut cursor = Cursor::new(text);
        let day = cursor.date()?;
        cursor.separator()?;
        cursor.time()?;
        cursor.offset()?;
        cursor.finished().then_some(day)
    }
}

impl fmt::Display for CivilDate {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

fn days_in(year: i32, month: u8) -> u8 {
    let leap = year % LEAP_CYCLE == 0 && (year % CENTURY != 0 || year % LEAP_CENTURY_CYCLE == 0);
    if month == FEBRUARY && leap {
        DAYS[usize::from(month - 1)] + 1
    } else {
        DAYS[usize::from(month - 1)]
    }
}

struct Cursor<'a> {
    rest: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            rest: text.as_bytes(),
        }
    }

    fn finished(&self) -> bool {
        self.rest.is_empty()
    }

    fn digits(&mut self, count: usize) -> Option<u32> {
        let (head, tail) = self.rest.split_at_checked(count)?;
        if !head.iter().all(u8::is_ascii_digit) {
            return None;
        }
        self.rest = tail;
        Some(head.iter().fold(0, |sum, digit| sum * 10 + u32::from(digit - b'0')))
    }

    fn expect(&mut self, wanted: &[u8]) -> Option<()> {
        let (first, tail) = self.rest.split_first()?;
        wanted.contains(first).then(|| self.rest = tail)
    }

    fn date(&mut self) -> Option<CivilDate> {
        let year = self.digits(YEAR_DIGITS)?;
        self.expect(b"-")?;
        let month = self.digits(PAIR_DIGITS)?;
        self.expect(b"-")?;
        let day = self.digits(PAIR_DIGITS)?;
        CivilDate::new(i32::try_from(year).ok()?, u8::try_from(month).ok()?, u8::try_from(day).ok()?)
    }

    fn separator(&mut self) -> Option<()> {
        self.expect(b"Tt")
    }

    fn time(&mut self) -> Option<()> {
        (self.digits(PAIR_DIGITS)? <= MAX_HOUR).then_some(())?;
        self.expect(b":")?;
        (self.digits(PAIR_DIGITS)? <= MAX_MINUTE_OR_SECOND).then_some(())?;
        if self.expect(b":").is_some() {
            (self.digits(PAIR_DIGITS)? <= MAX_MINUTE_OR_SECOND).then_some(())?;
            self.fraction()?;
        }
        Some(())
    }

    fn fraction(&mut self) -> Option<()> {
        if self.expect(b".").is_none() {
            return Some(());
        }
        let length = self.rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
        (1..=MAX_FRACTION_DIGITS).contains(&length).then_some(())?;
        self.rest = &self.rest[length..];
        Some(())
    }

    fn offset(&mut self) -> Option<()> {
        if self.expect(b"Zz").is_some() {
            return Some(());
        }
        self.expect(b"+-")?;
        (self.digits(PAIR_DIGITS)? <= MAX_OFFSET_HOUR).then_some(())?;
        self.expect(b":")?;
        (self.digits(PAIR_DIGITS)? <= MAX_MINUTE_OR_SECOND).then_some(())?;
        if self.expect(b":").is_some() {
            (self.digits(PAIR_DIGITS)? <= MAX_MINUTE_OR_SECOND).then_some(())?;
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::CivilDate;

    #[test]
    fn parses_dates_and_date_times() {
        let day = CivilDate::new(2027, 1, 31);
        assert_eq!(CivilDate::parse("2027-01-31"), day);
        assert_eq!(CivilDate::parse_date_time("2027-01-31T10:00:00.5+02:00"), day);
        assert_eq!(CivilDate::parse_date_time("2027-01-31t10:00z"), day);
    }

    #[test]
    fn rejects_what_is_not_a_date() {
        assert_eq!(CivilDate::parse("2027-02-29"), None);
        assert_eq!(CivilDate::parse("soon"), None);
        assert_eq!(CivilDate::parse("2027-01-31T10:00:00Z"), None);
        assert_eq!(CivilDate::parse_date_time("2027-01-31T10:00:00"), None);
        assert_eq!(CivilDate::parse_date_time("2027-01-31"), None);
    }

    #[test]
    fn orders_and_prints_in_calendar_order() {
        let early = CivilDate::new(2026, 12, 31);
        let late = CivilDate::new(2027, 1, 1);
        assert!(early < late);
        assert_eq!(late.map(|day| day.to_string()).as_deref(), Some("2027-01-01"));
    }
}
