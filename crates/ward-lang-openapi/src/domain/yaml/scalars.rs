//! Reads the quoted scalars and resolves the type of plain scalars by the YAML 1.2 core schema.

use super::cursor::{is_break, is_space};
use super::parser::Parser;
use super::source::Res;
use super::syntax;

/// The digits of a `\u` escape and of a `\U` escape.
const SHORT_UNICODE_DIGITS: usize = 4;
const LONG_UNICODE_DIGITS: usize = 8;

const HEX: u32 = 16;
const SINGLE: char = '\'';
const DOUBLE: char = '"';
const BACKSLASH: char = '\\';
const UNKNOWN_ESCAPE: &str = "unknown escape sequence in a double-quoted string";
const BAD_ESCAPE: &str = "invalid escape sequence in a double-quoted string";

/// The kind a plain scalar has: null, boolean, number or string.
pub(super) fn kind_of(plain: &str) -> &'static str {
    if plain.is_empty() || matches!(plain, "null" | "Null" | "NULL" | "~") {
        syntax::NULL
    } else if matches!(plain, "true" | "True" | "TRUE" | "false" | "False" | "FALSE") {
        syntax::BOOLEAN
    } else if is_integer(plain) || is_float(plain) || is_infinity(plain) {
        syntax::NUMBER
    } else {
        syntax::STRING
    }
}

fn digits(text: &[char], accept: impl Fn(char) -> bool) -> usize {
    text.iter().take_while(|c| accept(**c)).count()
}

fn unsigned(text: &[char]) -> &[char] {
    match text.first() {
        Some('-' | '+') => &text[1..],
        _ => text,
    }
}

fn all(text: &[char], accept: impl Fn(char) -> bool) -> bool {
    !text.is_empty() && digits(text, accept) == text.len()
}

fn is_integer(plain: &str) -> bool {
    let text: Vec<char> = plain.chars().collect();
    all(unsigned(&text), |c| c.is_ascii_digit())
        || text.starts_with(&['0', 'o']) && all(&text[2..], |c| ('0'..='7').contains(&c))
        || text.starts_with(&['0', 'x']) && all(&text[2..], |c| c.is_ascii_hexdigit())
}

/// `[-+]?(\.[0-9]+|[0-9]+(\.[0-9]*)?)([eE][-+]?[0-9]+)?`
fn is_float(plain: &str) -> bool {
    let text: Vec<char> = plain.chars().collect();
    let rest = unsigned(&text);
    let after_mantissa = if rest.first() == Some(&'.') {
        let count = digits(&rest[1..], |c| c.is_ascii_digit());
        if count == 0 { return false }
        1 + count
    } else {
        let whole = digits(rest, |c| c.is_ascii_digit());
        if whole == 0 { return false }
        if rest.get(whole) == Some(&'.') {
            whole + 1 + digits(&rest[whole + 1..], |c| c.is_ascii_digit())
        } else {
            whole
        }
    };
    let exponent = &rest[after_mantissa..];
    exponent.is_empty() || is_exponent(exponent)
}

fn is_exponent(text: &[char]) -> bool {
    matches!(text.first(), Some('e' | 'E')) && all(unsigned(&text[1..]), |c| c.is_ascii_digit())
}

fn is_infinity(plain: &str) -> bool {
    let unsigned_plain = plain.strip_prefix(['-', '+']).unwrap_or(plain);
    let signed_ok = matches!(unsigned_plain, ".inf" | ".Inf" | ".INF");
    signed_ok || matches!(plain, ".nan" | ".NaN" | ".NAN")
}

fn simple_escape(code: char) -> Option<char> {
    match code {
        'n' => Some('\n'),
        't' | '\t' => Some('\t'),
        'r' => Some('\r'),
        'b' => Some('\u{8}'),
        'f' => Some('\u{c}'),
        '0' => Some('\0'),
        'a' => Some('\u{7}'),
        'e' => Some('\u{1b}'),
        'v' => Some('\u{b}'),
        '/' | DOUBLE | BACKSLASH | ' ' => Some(code),
        'N' => Some('\u{85}'),
        '_' => Some('\u{a0}'),
        'L' => Some('\u{2028}'),
        'P' => Some('\u{2029}'),
        _ => None,
    }
}

fn hex_digits(code: char) -> Option<usize> {
    match code {
        'x' => Some(2),
        'u' => Some(SHORT_UNICODE_DIGITS),
        'U' => Some(LONG_UNICODE_DIGITS),
        _ => None,
    }
}

impl Parser {
    /// Reads a single-quoted scalar from the opening quote; leaves the cursor after the closing.
    pub(super) fn single_quoted(&mut self) -> Res<String> {
        let start = self.pos;
        self.pos += 1;
        let mut text = String::new();
        loop {
            if self.eof() {
                return Err(self.fail("unterminated single-quoted string", start));
            }
            let c = self.peek();
            if c == SINGLE && self.char_at(self.pos + 1) == SINGLE {
                text.push(SINGLE);
                self.pos += 2;
            } else if c == SINGLE {
                self.pos += 1;
                return Ok(text);
            } else if is_break(c) {
                self.fold(&mut text, start)?;
            } else {
                text.push(c);
                self.pos += 1;
            }
        }
    }

    /// Reads a double-quoted scalar from the opening quote; leaves the cursor after the closing.
    pub(super) fn double_quoted(&mut self) -> Res<String> {
        let start = self.pos;
        self.pos += 1;
        let mut text = String::new();
        loop {
            if self.eof() {
                return Err(self.fail("unterminated double-quoted string", start));
            }
            let c = self.peek();
            if c == DOUBLE {
                self.pos += 1;
                return Ok(text);
            } else if c == BACKSLASH {
                self.escape(&mut text, start)?;
            } else if is_break(c) {
                self.fold(&mut text, start)?;
            } else {
                text.push(c);
                self.pos += 1;
            }
        }
    }

    /// Folds the line breaks inside a quoted scalar: one break is a space, more are newlines.
    fn fold(&mut self, text: &mut String, start: usize) -> Res<()> {
        text.truncate(text.trim_end_matches(is_space).len());
        let mut breaks = 0;
        while is_break(self.peek()) {
            self.skip_break();
            breaks += 1;
            self.skip_spaces();
        }
        if self.eof() {
            return Err(self.fail("unterminated quoted string", start));
        }
        if breaks == 1 {
            text.push(' ');
        } else {
            text.push_str(&"\n".repeat(breaks - 1));
        }
        Ok(())
    }

    fn escape(&mut self, text: &mut String, start: usize) -> Res<()> {
        let at = self.pos;
        let code = self.char_at(at + 1);
        self.pos += 2;
        if let Some(simple) = simple_escape(code) {
            text.push(simple);
        } else if let Some(count) = hex_digits(code) {
            self.hex(text, count, at)?;
        } else if is_break(code) {
            self.pos = at + 1;
            self.skip_break();
            self.skip_spaces();
        } else {
            return Err(self.fail(UNKNOWN_ESCAPE, at));
        }
        if self.eof() {
            return Err(self.fail("unterminated double-quoted string", start));
        }
        Ok(())
    }

    fn hex(&mut self, text: &mut String, count: usize, at: usize) -> Res<()> {
        let from = self.pos;
        let mut value: u32 = 0;
        for index in from..from + count {
            let digit = self
                .char_at(index)
                .to_digit(HEX)
                .ok_or_else(|| self.fail(BAD_ESCAPE, at))?;
            value = value * HEX + digit;
        }
        let c = char::from_u32(value).ok_or_else(|| self.fail(BAD_ESCAPE, at))?;
        text.push(c);
        self.pos = from + count;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{hex_digits, simple_escape};

    #[test]
    fn a_double_quoted_escape_names_its_character_and_a_hex_escape_its_digit_count() {
        let named: Vec<Option<char>> = "ntrbf0aev/\"\\ N_LPz".chars().map(simple_escape).collect();
        let expected = ['\n', '\t', '\r', '\u{8}', '\u{c}', '\0', '\u{7}', '\u{1b}', '\u{b}', '/', '"', '\\', ' ', '\u{85}', '\u{a0}', '\u{2028}', '\u{2029}'].map(Some);
        assert_eq!(named[..17], expected);
        assert_eq!(named[17], None);
        assert_eq!(simple_escape('\t'), Some('\t'));
        assert_eq!(['x', 'u', 'U', 'q'].map(hex_digits), [Some(2), Some(4), Some(8), None]);
    }
}
