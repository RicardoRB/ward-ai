//! The few JavaScript conversions the Spectral rules depend on.
use crate::domain::document::{DocNode, Kind};

/// `Number(text)`: an empty text is 0 and a text that is not a number is NaN.
pub(super) fn number(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    if is_decimal(trimmed) {
        trimmed.parse().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

fn digits(bytes: &[u8], from: usize) -> usize {
    bytes
        .get(from..)
        .map_or(0, |rest| rest.iter().take_while(|byte| byte.is_ascii_digit()).count())
}

/// Tells whether the text is `[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?`.
fn is_decimal(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let whole = digits(bytes, index);
    index += whole;
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        let fraction = digits(bytes, index);
        if whole == 0 && fraction == 0 {
            return false;
        }
        index += fraction;
    } else if whole == 0 {
        return false;
    }
    if matches!(bytes.get(index), Some(b'e' | b'E')) {
        index += 1;
        index += usize::from(matches!(bytes.get(index), Some(b'+' | b'-')));
        let exponent = digits(bytes, index);
        if exponent == 0 {
            return false;
        }
        index += exponent;
    }
    index == bytes.len()
}

/// The string template of a member: `undefined` when it is missing, else its text.
pub(super) fn text(object: &DocNode, key: &str) -> String {
    object
        .get(key)
        .map_or_else(|| "undefined".to_owned(), |node| node.text.clone())
}

/// The name Spectral gives the type of a value: `integer` only when `integers` says to look for it.
pub(super) fn type_of(value: &DocNode, integers: bool) -> &'static str {
    match value.kind {
        Kind::String => "string",
        Kind::Boolean => "boolean",
        Kind::Null => "null",
        Kind::Array => "array",
        Kind::Object => "object",
        Kind::Number if integers && is_integer(&value.text) => "integer",
        Kind::Number => "number",
    }
}

fn is_integer(text: &str) -> bool {
    let value = number(text);
    value.is_finite() && value == value.round()
}

/// `printValue` of Spectral: a scalar as JSON, an array as `Array[]`.
pub(super) fn print(value: &DocNode) -> String {
    match value.kind {
        Kind::String => print_text(&value.text),
        Kind::Number if is_integer(&value.text) => format!("{:.0}", number(&value.text)),
        Kind::Number => number(&value.text).to_string(),
        Kind::Boolean => value.text.clone(),
        Kind::Null => "null".to_owned(),
        Kind::Array => "Array[]".to_owned(),
        Kind::Object => "Object{}".to_owned(),
    }
}

/// `JSON.stringify` of a string.
pub(super) fn print_text(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}
