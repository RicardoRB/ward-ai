//! The stored tokens of one file for the duplicate-code rules, so that a run parses only the files
//! that changed. The text is that of a summary entry (the digest of the body, then the body) with
//! the numbers of a file entry. The body is the distinct token values of the file, each with its
//! length, then whether end columns are inclusive, and then each token: the place of its value
//! among them and its span, written as the difference from the token before it.

use crate::application::rule::cache::{decode_summary, digest, encode_summary};
use crate::application::rule::file_entry_codec::wire::{apply, difference, number_to, Cursor, Decoded, NotAnEntry};
use crate::domain::duplicates::{DuplicateCodeOptions, Token};
use std::collections::HashMap;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{SourceUnit, Span};

/// The number of the entry format, raised when the encoding or what a token is changes.
const FORMAT: &str = "3";

// The shapes of a span, in the lowest bits of its head. Most tokens follow the one before on its
// line and are as wide in columns as in offsets, so only their offsets are written. Frontends
// differ in the end column of a token, the column of its last character or the one after it, so an
// entry says which of the two (`inclusive`, 1 or 0) its tokens follow.
const SAME_LINE: u64 = 0;
const LATER_LINE: u64 = 1;
const ANY: u64 = 2;
const SHAPE_BITS: u32 = 2;

/// The tokens of an entry.
pub(super) struct Stored<'a> {
    /// The distinct values, in the order of their first tokens.
    pub(super) values: Vec<&'a str>,
    /// For each token the place of its value in `values`, and its span.
    pub(super) tokens: Vec<(usize, Span)>,
}

/// Where the token before ends; `column` is the one after its last character.
#[derive(Clone, Copy)]
struct End {
    offset: usize,
    line: usize,
    column: usize,
}

const START: End = End { offset: 0, line: 1, column: 1 };

impl End {
    fn of(span: Span, inclusive: usize) -> Self {
        Self { offset: span.end_offset(), line: span.end_line(), column: span.end_column() + inclusive }
    }
}

/// Whether the end columns of `tokens` are those of their last characters, as the first token on
/// one line shows. A token that does not follow it is written whole.
fn inclusive_columns(tokens: &[Token]) -> usize {
    let first = tokens.iter().map(|token| token.span).find(|span| span.end_line() == span.start_line() && span.end_offset() > span.start_offset());
    usize::from(first.is_some_and(|span| span.end_column() + 1 == span.start_column() + span.end_offset() - span.start_offset()))
}

/// The key of the entry of `unit`: the engine release, the language, path and text of the file,
/// and the options that change its tokens. The path, because a frontend reads it.
pub(super) fn key(release: &str, unit: &SourceUnit, options: &DuplicateCodeOptions) -> String {
    let language = format!("{:?}", unit.language());
    let ignored = format!("{} {} {}", options.ignore_literals, options.ignore_identifiers, options.ignore_annotations);
    digest(&["tokens-entry", FORMAT, release, &language, unit.path(), &sha256(unit.text()), &ignored])
}

/// The text of the entry of `tokens`.
pub(super) fn encode(tokens: &[Token]) -> String {
    let mut places: HashMap<&str, usize> = HashMap::new();
    let mut values: Vec<&str> = Vec::new();
    let mut data = String::new();
    let mut end = START;
    let inclusive = inclusive_columns(tokens);
    for token in tokens {
        let place = *places.entry(&token.value).or_insert(values.len());
        if place == values.len() {
            values.push(&token.value);
        }
        number_to(&mut data, place as u64);
        span_to(&mut data, token.span, end, inclusive);
        end = End::of(token.span, inclusive);
    }
    let mut body = String::new();
    number_to(&mut body, values.len() as u64);
    for value in values {
        number_to(&mut body, value.len() as u64);
        body.push_str(value);
    }
    number_to(&mut body, inclusive as u64);
    number_to(&mut body, tokens.len() as u64);
    body.push_str(&data);
    encode_summary(&body)
}

fn span_to(data: &mut String, span: Span, end: End, inclusive: usize) {
    let gap = difference(span.start_offset(), end.offset);
    let length = span.end_offset() - span.start_offset();
    let one_line = span.end_line() == span.start_line() && span.end_column() + inclusive == span.start_column() + length;
    let same_line = span.start_line() == end.line && span.start_column() + end.offset == end.column + span.start_offset();
    let shape = match (one_line, same_line) {
        (true, true) => SAME_LINE,
        (true, false) if span.start_line() > end.line => LATER_LINE,
        _ => ANY,
    };
    number_to(data, gap << SHAPE_BITS | shape);
    number_to(data, length as u64);
    if shape == LATER_LINE {
        number_to(data, (span.start_line() - end.line) as u64);
        number_to(data, span.start_column() as u64);
    } else if shape == ANY {
        number_to(data, difference(span.start_line(), end.line));
        number_to(data, span.start_column() as u64);
        number_to(data, difference(span.end_line(), span.start_line()));
        number_to(data, span.end_column() as u64);
    }
}

/// The tokens in `text`; none when `text` is not exactly an entry.
pub(super) fn decode(text: &str) -> Option<Stored<'_>> {
    read(decode_summary(text)?.as_bytes()).ok()
}

fn read(body: &[u8]) -> Decoded<Stored<'_>> {
    let mut cursor = Cursor::new(body);
    let mut values = Vec::new();
    for _ in 0..cursor.number()? {
        values.push(cursor.text()?);
    }
    let inclusive = usize::from(cursor.flag()?);
    let mut tokens = Vec::new();
    let mut end = START;
    for _ in 0..cursor.number()? {
        let place = cursor.number()?;
        let span = read_span(&mut cursor, end, inclusive)?;
        if place >= values.len() {
            return Err(NotAnEntry);
        }
        tokens.push((place, span));
        end = End::of(span, inclusive);
    }
    cursor.at_end().then_some(Stored { values, tokens }).ok_or(NotAnEntry)
}

fn read_span(cursor: &mut Cursor, end: End, inclusive: usize) -> Decoded<Span> {
    let head = cursor.number()? as u64;
    let start_offset = apply(head >> SHAPE_BITS, end.offset)?;
    let length = cursor.number()?;
    let end_offset = start_offset.checked_add(length).ok_or(NotAnEntry)?;
    let shape = head & ((1 << SHAPE_BITS) - 1);
    let (start_line, start_column) = match shape {
        SAME_LINE => (end.line, apply(head >> SHAPE_BITS, end.column)?),
        LATER_LINE => (end.line.checked_add(cursor.number()?).ok_or(NotAnEntry)?, cursor.number()?),
        ANY => (cursor.moved(end.line)?, cursor.number()?),
        _ => return Err(NotAnEntry),
    };
    let (end_line, end_column) = if shape == ANY {
        (cursor.moved(start_line)?, cursor.number()?)
    } else {
        (start_line, start_column.checked_add(length).and_then(|after| after.checked_sub(inclusive)).ok_or(NotAnEntry)?)
    };
    Span::new(start_line, start_column, end_line, end_column, start_offset, end_offset).map_err(|_| NotAnEntry)
}

#[cfg(test)]
mod tests;
