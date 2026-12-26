//! The literal rules of the Flow lexer: identifiers, numbers, strings and regular expressions.
//! Each function reads from the start of a slice and returns the length it matches.

use super::kind::Kind;
use super::lexer_default::is_line_terminator;

/// The characters of a braced unicode escape that are not digits: `u`, `{` and `}`.
const BRACED_ESCAPE_FRAME: usize = 3;
/// The digits of the fixed form `\uXXXX`.
const FIXED_ESCAPE_DIGITS: usize = 4;
/// `xNN`: the letter and two digits of a byte escape after the backslash.
const HEX_ESCAPE_LEN: usize = 3;
/// The `0` and the letter that open a number of another radix.
const PREFIX_LEN: usize = 2;

/// `[\p{L}]`, which Java's `Character.isLetter` also tests.
pub(super) fn is_letter(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_alphabetic()
    } else {
        c.is_alphabetic()
    }
}

/// `[\p{Nd}]`, which Java's `Character.isDigit` also tests.
pub(super) fn is_digit(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_digit()
    } else {
        c.is_numeric()
    }
}

/// `[\p{Mn}]`: the combining marks of the common blocks.
fn is_mark(c: char) -> bool {
    matches!(c,
        '\u{300}'..='\u{36f}'
        | '\u{1ab0}'..='\u{1aff}'
        | '\u{1dc0}'..='\u{1dff}'
        | '\u{20d0}'..='\u{20ff}'
        | '\u{fe20}'..='\u{fe2f}')
}

/// `[\p{Pc}]`: the connector punctuation.
fn is_connector(c: char) -> bool {
    matches!(
        c,
        '_' | '\u{203f}' | '\u{2040}' | '\u{2054}' | '\u{fe33}' | '\u{fe34}' | '\u{fe4d}'
            ..='\u{fe4f}' | '\u{ff3f}'
    )
}

fn is_hex(c: char) -> bool {
    c == '_' || c.is_ascii_hexdigit()
}

fn at(text: &[char], i: usize) -> Option<char> {
    text.get(i).copied()
}

fn count(text: &[char], from: usize, test: impl Fn(char) -> bool) -> usize {
    text.iter().skip(from).take_while(|&&c| test(c)).count()
}

/// `'u' HexDigit{4}` or `'u{' HexDigit{min,} '}'` at `i`, as a length.
fn unicode_escape(text: &[char], i: usize, min: usize) -> Option<usize> {
    if at(text, i) != Some('u') {
        return None;
    }
    if at(text, i + 1) == Some('{') {
        let digits = count(text, i + 2, is_hex);
        return (digits >= min && at(text, i + 2 + digits) == Some('}')).then_some(digits + BRACED_ESCAPE_FRAME);
    }
    (count(text, i + 1, is_hex) >= FIXED_ESCAPE_DIGITS).then_some(1 + FIXED_ESCAPE_DIGITS)
}

/// The length of `IdentifierStart` at `i`, or 0.
fn identifier_start(text: &[char], i: usize) -> usize {
    match at(text, i) {
        Some('\\') => unicode_escape(text, i + 1, 2).map_or(0, |len| len + 1),
        Some(c) if is_letter(c) || c == '$' || c == '_' => 1,
        _ => 0,
    }
}

/// The length of `IdentifierPart` at `i`, or 0.
fn identifier_part(text: &[char], i: usize) -> usize {
    let start = identifier_start(text, i);
    if start > 0 {
        return start;
    }
    match at(text, i) {
        Some(c) if is_digit(c) || is_mark(c) || is_connector(c) => 1,
        Some('\u{200c}' | '\u{200d}') => 1,
        _ => 0,
    }
}

/// The length of `Identifier`, or 0 when no identifier starts here.
pub(super) fn identifier_len(text: &[char]) -> usize {
    let mut len = identifier_start(text, 0);
    if len == 0 {
        return 0;
    }
    loop {
        let part = identifier_part(text, len);
        if part == 0 {
            return len;
        }
        len += part;
    }
}

/// `DecimalIntegerLiteral`: `'0' | [1-9] [0-9_]*`, as a length.
fn decimal_integer(text: &[char]) -> usize {
    match at(text, 0) {
        Some('0') => 1,
        Some('1'..='9') => 1 + count(text, 1, |c| c.is_ascii_digit() || c == '_'),
        _ => 0,
    }
}

/// `ExponentPart` at `i`, as a length (0 when there is none).
fn exponent(text: &[char], i: usize) -> usize {
    if !matches!(at(text, i), Some('e' | 'E')) {
        return 0;
    }
    let sign = usize::from(matches!(at(text, i + 1), Some('+' | '-')));
    let digits = count(text, i + 1 + sign, |c| c.is_ascii_digit() || c == '_');
    if digits == 0 { 0 } else { 1 + sign + digits }
}

/// `'.' [0-9] [0-9_]*` at `i`, as a length (0 when there is none).
fn fraction(text: &[char], i: usize) -> usize {
    if at(text, i) == Some('.') && at(text, i + 1).is_some_and(|c| c.is_ascii_digit()) {
        2 + count(text, i + 2, |c| c.is_ascii_digit() || c == '_')
    } else {
        0
    }
}

fn decimal_literal(text: &[char]) -> usize {
    let integer = decimal_integer(text);
    let point = fraction(text, integer);
    if integer == 0 && point == 0 {
        return 0;
    }
    integer + point + exponent(text, integer + point)
}

/// `'0' [prefix] first rest*`, as a length (0 when it does not match).
fn prefixed(text: &[char], prefix: char, digit: fn(char) -> bool, underscore: bool) -> usize {
    let prefix_matches = at(text, 1).is_some_and(|c| c.eq_ignore_ascii_case(&prefix));
    if at(text, 0) != Some('0') || !prefix_matches || !at(text, PREFIX_LEN).is_some_and(digit) {
        return 0;
    }
    PREFIX_LEN + count(text, PREFIX_LEN, |c| digit(c) || underscore && c == '_')
}

fn with_n(text: &[char], len: usize) -> usize {
    if len > 0 && at(text, len) == Some('n') {
        len + 1
    } else {
        0
    }
}

/// The type and length of the numeric literal at the start of `text`: the longest of the numeric
/// rules, the first of them on a tie.
pub(super) fn number(text: &[char], strict: bool) -> (Kind, usize) {
    let hex = prefixed(text, 'x', |c| c.is_ascii_hexdigit(), true);
    let octal2 = prefixed(text, 'o', |c| matches!(c, '0'..='7'), true);
    let binary = prefixed(text, 'b', |c| matches!(c, '0' | '1'), true);
    let octal = if !strict && at(text, 0) == Some('0') {
        let digits = count(text, 1, |c| matches!(c, '0'..='7'));
        if digits > 0 { 1 + digits } else { 0 }
    } else {
        0
    };
    let candidates = [
        (Kind::DecimalLiteral, decimal_literal(text)),
        (Kind::HexIntegerLiteral, hex),
        (Kind::OctalIntegerLiteral, octal),
        (Kind::OctalIntegerLiteral2, octal2),
        (Kind::BinaryIntegerLiteral, binary),
        (Kind::BigHexIntegerLiteral, with_n(text, hex)),
        (Kind::BigOctalIntegerLiteral, with_n(text, octal2)),
        (Kind::BigBinaryIntegerLiteral, with_n(text, binary)),
        (
            Kind::BigDecimalIntegerLiteral,
            with_n(text, decimal_integer(text)),
        ),
    ];
    candidates
        .iter()
        .fold((Kind::UnexpectedCharacter, 1), |best, &(kind, len)| {
            if len > best.1 || len == best.1 && best.0 == Kind::UnexpectedCharacter {
                (kind, len)
            } else {
                best
            }
        })
}

/// The length of the escape after a backslash at `i` in a string, or `None` when it is invalid.
fn string_escape(text: &[char], i: usize) -> Option<usize> {
    let c = at(text, i)?;
    if c == '\r' || c == '\n' || c == '\u{2028}' || c == '\u{2029}' {
        return Some(count(text, i, is_line_terminator));
    }
    match c {
        'x' => (is_hex_digit_at(text, i + 1) && is_hex_digit_at(text, i + 2)).then_some(HEX_ESCAPE_LEN),
        'u' => unicode_escape(text, i, 1),
        _ => Some(1),
    }
}

fn is_hex_digit_at(text: &[char], i: usize) -> bool {
    at(text, i).is_some_and(is_hex)
}

/// The length of the `StringLiteral` at the start of `text`, or `None` when it does not close.
pub(super) fn string_len(text: &[char]) -> Option<usize> {
    let quote = at(text, 0)?;
    let mut i = 1;
    loop {
        match at(text, i)? {
            c if c == quote => return Some(i + 1),
            '\r' | '\n' => return None,
            '\\' => i += 1 + string_escape(text, i + 1)?,
            _ => i += 1,
        }
    }
}

/// `RegularExpressionBackslashSequence` or `'[' RegularExpressionClassChar* ']'` at `i`.
fn regex_unit(text: &[char], i: usize) -> Option<usize> {
    match at(text, i)? {
        '\\' => at(text, i + 1)
            .filter(|&c| !is_line_terminator(c))
            .map(|_| 2),
        '[' => regex_class(text, i),
        c if is_line_terminator(c) || c == '/' => None,
        _ => Some(1),
    }
}

fn regex_class(text: &[char], open: usize) -> Option<usize> {
    let mut i = open + 1;
    loop {
        match at(text, i)? {
            ']' => return Some(i + 1 - open),
            '\\' => {
                at(text, i + 1).filter(|&c| !is_line_terminator(c))?;
                i += 2;
            }
            c if is_line_terminator(c) => return None,
            _ => i += 1,
        }
    }
}

/// The length of the `RegularExpressionLiteral` at the start of `text`, or `None`.
pub(super) fn regex_len(text: &[char]) -> Option<usize> {
    if at(text, 0) != Some('/') || at(text, 1) == Some('*') {
        return None;
    }
    let mut i = 1;
    while at(text, i) != Some('/') {
        i += regex_unit(text, i)?;
    }
    if i == 1 {
        return None;
    }
    i += 1;
    loop {
        let part = identifier_part(text, i);
        if part == 0 {
            return Some(i);
        }
        i += part;
    }
}
