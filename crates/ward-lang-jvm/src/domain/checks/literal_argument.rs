//! A call whose first argument is a string literal that the callee cannot accept: a regular
//! expression that does not compile, a time zone ID the JDK does not know, or a zone ID that
//! `ZoneId.of` rejects.
use super::support::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const TIME_ZONES: &str = include_str!("data/time_zone_ids.txt");
const ZONES: &str = include_str!("data/zone_ids.txt");
const MAX_OFFSET_HOURS: u32 = 18;
const MAX_SEXAGESIMAL: u32 = 59;

/// What the literal must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A regular expression.
    Regex,
    /// A `TimeZone` ID.
    TimeZone,
    /// A `ZoneId` ID.
    ZoneId,
}

impl Mode {
    /// The mode written in a rule body.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written.to_lowercase().as_str() {
            "regex" => Some(Self::Regex),
            "time_zone" => Some(Self::TimeZone),
            "zone_id" => Some(Self::ZoneId),
            _ => None,
        }
    }

    fn valid(self, literal: &str) -> bool {
        match self {
            Self::Regex => JavaRegex::new(literal).is_ok(),
            Self::TimeZone => in_list(TIME_ZONES, literal) || custom_zone(literal),
            Self::ZoneId => in_list(ZONES, literal) || offset_zone(literal),
        }
    }
}

fn in_list(list: &str, id: &str) -> bool {
    list.lines().any(|line| line == id)
}

/// `GMT` followed by a sign, one or two hour digits and optional minutes.
fn custom_zone(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("GMT") else {
        return false;
    };
    let Some(digits) = rest.strip_prefix(['+', '-']) else {
        return false;
    };
    let (hours, minutes) = match digits.split_once(':') {
        Some((hours, minutes)) => (hours, minutes),
        None if digits.len() > 2 => digits.split_at(digits.len() - 2),
        None => (digits, ""),
    };
    let numeric = |part: &str, low: usize, high: usize| {
        (low..=high).contains(&part.len()) && part.chars().all(|c| c.is_ascii_digit())
    };
    numeric(hours, 1, 2) && (minutes.is_empty() || numeric(minutes, 2, 2))
}

/// `Z`, or an offset such as `+02:00`, optionally after `UTC`, `GMT` or `UT`.
fn offset_zone(id: &str) -> bool {
    if id == "Z" {
        return true;
    }
    let bare = ["UTC", "GMT", "UT"]
        .iter()
        .find_map(|prefix| id.strip_prefix(prefix))
        .unwrap_or(id);
    let Some(digits) = bare.strip_prefix(['+', '-']) else {
        return false;
    };
    let parts: Vec<&str> = if digits.contains(':') {
        digits.split(':').collect()
    } else if digits.len() <= 2 {
        vec![digits]
    } else {
        digits
            .as_bytes()
            .chunks(2)
            .map(|chunk| std::str::from_utf8(chunk).unwrap_or(""))
            .collect()
    };
    let numbers: Option<Vec<u32>> = parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            let width_ok = if index == 0 {
                (1..=2).contains(&part.len())
            } else {
                part.len() == 2
            };
            (width_ok && part.chars().all(|c| c.is_ascii_digit()))
                .then(|| part.parse().ok())
                .flatten()
        })
        .collect();
    let Some(numbers) = numbers.filter(|n| (1..=3).contains(&n.len())) else {
        return false;
    };
    let rest = &numbers[1..];
    if numbers[0] == MAX_OFFSET_HOURS {
        return rest.iter().all(|n| *n == 0);
    }
    numbers[0] < MAX_OFFSET_HOURS && rest.iter().all(|n| *n <= MAX_SEXAGESIMAL)
}

fn unescape(literal: &str) -> String {
    let mut out = String::new();
    let mut escape = false;
    for next in literal.chars() {
        if escape {
            out.push(match next {
                'n' => '\n',
                't' => '\t',
                other => other,
            });
            escape = false;
        } else if next == '\\' {
            escape = true;
        } else {
            out.push(next);
        }
    }
    out
}

/// The finder of the `invalid-literal-argument` check; `{value}` is the literal.
pub fn literal_argument(mode: Mode, call: &str) -> Result<FindBoxed, String> {
    let argument = JavaRegex::new(&format!("(?:{call})\\(\"((?:[^\"\\\\]|\\\\.)*+)\"[,)]"))
        .map_err(|error| error.reason().to_owned())?;
    Ok(Box::new(move |root, _| {
        visits(root, &|kind| kind == "expression")
            .iter()
            .filter_map(|visit| {
                let found = argument.captures(&text(visit.node))?;
                let literal = unescape(found.text(1));
                (!mode.valid(&literal)).then(|| Hit::with(visit.node.span, literal))
            })
            .collect()
    }))
}
