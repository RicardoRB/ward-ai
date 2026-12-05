//! Looks ahead on a line to tell a mapping key from a scalar, and finds document markers.

use super::cursor::{is_break, is_space};
use super::parser::Parser;

const START: &str = "---";
const END: &str = "...";
const SINGLE: char = '\'';
const DOUBLE: char = '"';
const BACKSLASH: char = '\\';

impl Parser {
    /// Tells whether a block sequence entry (`-` then a blank) is at `offset`.
    pub(super) fn sequence_entry_at(&self, offset: usize) -> bool {
        self.char_at(offset) == '-' && self.is_blank_at(offset + 1)
    }

    /// Tells whether a document marker starts the line that starts at `line_start`.
    pub(super) fn marker_at(&self, line_start: usize) -> bool {
        self.starts_with(START, line_start) && self.is_blank_at(line_start + START.len())
            || self.starts_with(END, line_start) && self.is_blank_at(line_start + END.len())
    }

    /// The offset of the colon that ends a plain key starting at `from`.
    pub(super) fn plain_key_colon(&self, from: usize) -> Option<usize> {
        let mut at = from;
        while at < self.src.chars.len() && !is_break(self.char_at(at)) {
            let c = self.char_at(at);
            if c == ':' && self.is_blank_at(at + 1) {
                return Some(at);
            }
            if c == '#' && at > from && self.is_blank_at(at - 1) {
                return None;
            }
            at += 1;
        }
        None
    }

    /// The offset of the colon after a quoted key at `from`, or none when no key follows.
    pub(super) fn quoted_key_colon(&self, from: usize) -> Option<usize> {
        let quote = self.char_at(from);
        let mut at = from + 1;
        while at < self.src.chars.len() && !is_break(self.char_at(at)) {
            let c = self.char_at(at);
            let escaped = quote == DOUBLE && c == BACKSLASH
                || quote == SINGLE && c == SINGLE && self.char_at(at + 1) == SINGLE;
            if escaped {
                at += 1;
            } else if c == quote {
                return self.colon_after(at + 1);
            }
            at += 1;
        }
        None
    }

    fn colon_after(&self, from: usize) -> Option<usize> {
        let mut at = from;
        while is_space(self.char_at(at)) {
            at += 1;
        }
        (self.char_at(at) == ':' && self.is_blank_at(at + 1)).then_some(at)
    }
}
