//! A call whose first argument is a string literal that the callee cannot accept: a regular
//! expression that does not compile, a time zone ID the JDK does not know, or a zone ID that
//! `ZoneId.of` rejects.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The most fields of an offset: the hours, the minutes and the seconds.
const MAX_OFFSET_FIELDS: usize = 3;
/// The groups of the call pattern: the delimiter after the literal and the rest of the call.
const DELIMITER_GROUP: usize = 2;
const REST_GROUP: usize = 3;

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
            Self::Regex => compiles(literal),
            Self::TimeZone => in_list(TIME_ZONES, literal) || custom_zone(literal),
            Self::ZoneId => in_list(ZONES, literal) || offset_zone(literal),
        }
    }
}

/// Whether `java.util.regex` compiles `pattern`: it must pass the engine, and every `{` outside a
/// class and an escape must open a bound (`{n}`, `{n,}` or `{n,m}`), which Java demands and the
/// engine does not.
pub fn compiles(pattern: &str) -> bool {
    JavaRegex::new(pattern).is_ok() && repetitions_are_bounds(pattern)
}

fn repetitions_are_bounds(pattern: &str) -> bool {
    let chars: Vec<char> = pattern.chars().collect();
    let (mut i, mut class_depth) = (0, 0_usize);
    while i < chars.len() {
        match chars[i] {
            '\\' => i += escape_length(&chars, i),
            '[' => {
                class_depth += 1;
                i += 1;
            }
            ']' => {
                class_depth = class_depth.saturating_sub(1);
                i += 1;
            }
            '{' if class_depth == 0 => match bound_length(&chars[i + 1..]) {
                Some(length) => i += length + 1,
                None => return false,
            },
            _ => i += 1,
        }
    }
    true
}

/// The characters of the escape at `chars[at]`, with the braces of `\p{..}`, `\x{..}` and `\N{..}`
/// and the text of `\Q..\E`.
fn escape_length(chars: &[char], at: usize) -> usize {
    match chars.get(at + 1) {
        Some('Q') => chars[at..]
            .windows(2)
            .position(|pair| pair == ['\\', 'E'])
            .map_or(chars.len() - at, |end| end + 2),
        Some('p' | 'P' | 'x' | 'N') if chars.get(at + 2) == Some(&'{') => chars[at..]
            .iter()
            .position(|c| *c == '}')
            .map_or(chars.len() - at, |end| end + 1),
        Some(_) => 2,
        None => 1,
    }
}

/// The length of `n}`, `n,}` or `n,m}` at the start of `after`, the closing brace included.
fn bound_length(after: &[char]) -> Option<usize> {
    let digits = |from: usize| after[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let first = digits(0);
    if first == 0 {
        return None;
    }
    let mut end = first;
    if after.get(end) == Some(&',') {
        end += 1 + digits(end + 1);
    }
    (after.get(end) == Some(&'}')).then_some(end + 1)
}

/// Whether the flags argument that follows a pattern literal names `LITERAL`, so that the pattern
/// is matched as plain text. `delimiter` is the character after the literal and `rest` the text
/// after it.
pub fn literal_flag(delimiter: &str, rest: &str) -> bool {
    if delimiter != "," {
        return false;
    }
    let mut depth = 0_usize;
    let flags: String = rest
        .chars()
        .take_while(|c| match c {
            '(' => {
                depth += 1;
                true
            }
            ')' if depth == 0 => false,
            ')' => {
                depth -= 1;
                true
            }
            ',' => depth > 0,
            _ => true,
        })
        .collect();
    flags
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|word| word == "LITERAL")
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
    if id == "Z" || id == "UT" {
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
    let Some(numbers) = numbers.filter(|n| (1..=MAX_OFFSET_FIELDS).contains(&n.len())) else {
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
    let argument = JavaRegex::new(&format!("(?:{call})\\(\"((?:[^\"\\\\]|\\\\.)*+)\"([,)])(.*)"))
        .map_err(|error| error.reason().to_owned())?;
    Ok(Box::new(move |root, _| {
        visits(root, &|kind| kind == "expression")
            .iter()
            .filter_map(|visit| {
                let found = argument.captures(&text(visit.node))?;
                if literal_flag(found.text(DELIMITER_GROUP), found.text(REST_GROUP)) {
                    return None;
                }
                let literal = unescape(found.text(1));
                (!mode.valid(&literal)).then(|| Hit::with(visit.node.span, literal))
            })
            .collect()
    }))
}

#[cfg(test)]
mod tests {
    use super::{compiles, literal_flag};

    #[test]
    fn a_brace_that_opens_no_bound_does_not_compile() {
        for pattern in ["a{", "${name}", "a{,2}", "a{2", "{1}x{"] {
            assert!(!compiles(pattern), "{pattern}");
        }
    }

    #[test]
    fn bounds_classes_escapes_and_quotes_keep_their_braces() {
        for pattern in ["a{2}", "a{2,}", "a{2,3}", "[{]", "\\{", "\\p{Alpha}", "\\Q{\\E", "\\x{41}"] {
            assert!(compiles(pattern), "{pattern}");
        }
    }

    #[test]
    fn the_literal_flag_is_read_from_the_flags_argument_only() {
        assert!(literal_flag(",", "Pattern.LITERAL)"));
        assert!(literal_flag(",", "Pattern.LITERAL|Pattern.CASE_INSENSITIVE)"));
        assert!(literal_flag(",", "flags(a,b)|LITERAL).matcher(x)"));
        assert!(!literal_flag(",", "0).matcher(LITERAL)"));
        assert!(!literal_flag(",", "Pattern.UNICODE_LITERAL)"));
        assert!(!literal_flag(")", "LITERAL"));
    }
}
