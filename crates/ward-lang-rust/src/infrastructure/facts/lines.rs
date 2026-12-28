//! The spans of byte ranges of one file, without reading the file from its start for each. A fact
//! is placed for every expression, so [`Span::from_byte_range`], which counts from the start of
//! the text, makes the work of a long file grow with the square of its length.
use std::ops::Range;
use ward_analysis_api::domain::error::InvalidArgument;
use ward_analysis_api::domain::ir::Span;

/// The bytes between two counts of code points.
const BLOCK: usize = 64;

/// Where the lines of a text start, and how many code points come before every [`BLOCK`] bytes.
pub(super) struct Lines<'a> {
    text: &'a str,
    /// The byte each line starts at; lines end at `\n`.
    starts: Vec<usize>,
    /// The code points before byte `at * BLOCK`.
    before: Vec<usize>,
}

impl<'a> Lines<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        let starts = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1)).collect();
        let mut count = 0;
        let counts = text.as_bytes().chunks(BLOCK).map(|block| {
            count += code_points(block);
            count
        });
        let before = std::iter::once(0).chain(counts).collect();
        Self { text, starts, before }
    }

    /// What [`Span::from_byte_range`] gives for `range` of the text, its refusals included.
    pub(super) fn span(&self, range: Range<usize>) -> Result<Span, InvalidArgument> {
        let valid = range.start <= range.end && range.end <= self.text.len() && self.text.is_char_boundary(range.start) && self.text.is_char_boundary(range.end);
        if !valid {
            return Err(InvalidArgument::new("not a code point range of the text"));
        }
        let start = self.position(range.start);
        let end = if range.end > range.start { self.position(self.last(range.end)) } else { start };
        Span::new(start.line, start.column, end.line, end.column, start.offset, self.offset(range.end))
    }

    /// Where the code point that ends at `end`, above 0, starts.
    fn last(&self, end: usize) -> usize {
        let mut at = end - 1;
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        at
    }

    /// The code points before `byte`.
    fn offset(&self, byte: usize) -> usize {
        let block = byte / BLOCK;
        self.before[block] + code_points(&self.text.as_bytes()[block * BLOCK..byte])
    }

    fn position(&self, byte: usize) -> Position {
        let line = self.starts.partition_point(|&start| start <= byte);
        let offset = self.offset(byte);
        Position { line, column: 1 + offset - self.offset(self.starts[line - 1]), offset }
    }
}

/// A 1-based line and column and a 0-based code point offset.
#[derive(Clone, Copy)]
struct Position {
    line: usize,
    column: usize,
    offset: usize,
}

/// The code points that start in `bytes`, which may begin or end inside one.
fn code_points(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&byte| byte & 0b1100_0000 != 0b1000_0000).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every start of the text and past its end, with every end from a little before it (a
    /// reversed range) to a few code points after it, and the start and end of the text.
    fn gives_what_from_byte_range_gives(text: &str) {
        let lines = Lines::new(text);
        let beyond = text.len() + 2;
        for start in 0..=beyond {
            let near = start.saturating_sub(3)..=(start + 12).min(beyond);
            for (from, to) in near.map(|end| (start, end)).chain([(0, start), (start, text.len())]) {
                assert_eq!(lines.span(from..to), Span::from_byte_range(text, from..to), "{from}..{to} of {text:?}");
            }
        }
    }

    #[test]
    fn a_span_is_the_one_counted_from_the_start_of_the_text() {
        // Two, three and four byte code points, CRLF, a lone return, empty lines and a tab.
        let mixed = "a\u{e9}\r\nx \u{20ac} \u{1f600}\ty\r\n\r\n\n\rz\n";
        for text in ["", "\n", "\r\n", "a", "ab\ncd", "\u{1f600}", mixed] {
            gives_what_from_byte_range_gives(text);
        }
        // Code points that lie across the counted blocks, on short lines and on one long line.
        for shift in 0..4 {
            gives_what_from_byte_range_gives(&format!("{}{}", "a".repeat(shift), mixed.repeat(12)));
            gives_what_from_byte_range_gives(&format!("{}{}", "a".repeat(shift), "\u{1f600}\u{20ac}\u{e9}b".repeat(20)));
        }
        // A text that ends exactly where a block does.
        gives_what_from_byte_range_gives(&"abc\n".repeat(BLOCK / 2));
    }
}
