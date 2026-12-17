//! A region of a source text.

use crate::domain::error::InvalidArgument;
use std::ops::Range;

/// A region of a source text. Lines and columns are 1-based and the end column is inclusive.
///
/// Columns and offsets count code points, not UTF-16 units and not bytes: ANTLR reads the text
/// through a `CodePointCharStream`, so an emoji is one column and one offset. Lines end at `\n`.
/// Use [`Span::byte_range`] and [`Span::from_byte_range`] to move between offsets and the byte
/// positions of a Rust `str`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Span {
    // 32 bits each: a tree holds millions of spans, and no source text has over 4 billion code points.
    start_line: u32,
    start_column: u32,
    end_line: u32,
    end_column: u32,
    start_offset: u32,
    end_offset: u32,
}

/// A position in a text: 1-based line and column, 0-based code point offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Position {
    line: usize,
    column: usize,
    offset: usize,
}

impl Span {
    /// The place of a name that is in no file, such as a builtin.
    pub const NOWHERE: Self = Self {
        start_line: 1,
        start_column: 1,
        end_line: 1,
        end_column: 1,
        start_offset: 0,
        end_offset: 0,
    };

    /// A span, or the rule it breaks.
    ///
    /// # Errors
    /// Fails when a line or column is below 1, the end offset precedes the start offset, or the end
    /// precedes the start.
    pub fn new(
        start_line: usize,
        start_column: usize,
        end_line: usize,
        end_column: usize,
        start_offset: usize,
        end_offset: usize,
    ) -> Result<Self, InvalidArgument> {
        if start_line < 1 || start_column < 1 || end_line < 1 || end_column < 1 {
            return Err(InvalidArgument::new("line and column are 1-based"));
        }
        if end_offset < start_offset {
            return Err(InvalidArgument::new("end offset precedes start offset"));
        }
        if end_line < start_line || end_line == start_line && end_column < start_column {
            return Err(InvalidArgument::new("end precedes start"));
        }
        let fit = |value: usize| u32::try_from(value).map_err(|_| InvalidArgument::new("a position is beyond 4 billion"));
        Ok(Self {
            start_line: fit(start_line)?,
            start_column: fit(start_column)?,
            end_line: fit(end_line)?,
            end_column: fit(end_column)?,
            start_offset: fit(start_offset)?,
            end_offset: fit(end_offset)?,
        })
    }

    /// The first line, 1-based.
    #[must_use]
    pub const fn start_line(&self) -> usize {
        self.start_line as usize
    }

    /// The first column, 1-based, in code points.
    #[must_use]
    pub const fn start_column(&self) -> usize {
        self.start_column as usize
    }

    /// The last line, 1-based.
    #[must_use]
    pub const fn end_line(&self) -> usize {
        self.end_line as usize
    }

    /// The column of the last code point, 1-based.
    #[must_use]
    pub const fn end_column(&self) -> usize {
        self.end_column as usize
    }

    /// The offset of the first code point, 0-based.
    #[must_use]
    pub const fn start_offset(&self) -> usize {
        self.start_offset as usize
    }

    /// The offset after the last code point.
    #[must_use]
    pub const fn end_offset(&self) -> usize {
        self.end_offset as usize
    }

    /// The bytes of `text` this span covers, or `None` when the span ends after the text.
    #[must_use]
    pub fn byte_range(&self, text: &str) -> Option<Range<usize>> {
        let start = byte_of(text, self.start_offset())?;
        let end = start + byte_of(&text[start..], self.end_offset() - self.start_offset())?;
        Some(start..end)
    }

    /// The span of a byte range of `text`. The end position is that of the last code point of the
    /// range, or the start position when the range is empty.
    ///
    /// # Errors
    /// Fails when the range is reversed, ends after the text or cuts a code point in two.
    pub fn from_byte_range(text: &str, range: Range<usize>) -> Result<Self, InvalidArgument> {
        let valid = range.start <= range.end
            && range.end <= text.len()
            && text.is_char_boundary(range.start)
            && text.is_char_boundary(range.end);
        if !valid {
            return Err(InvalidArgument::new("not a code point range of the text"));
        }
        let start = position(text, range.start);
        let last = text[..range.end].char_indices().next_back().map(|(at, _)| at);
        let end = match last {
            Some(at) if range.end > range.start => position(text, at),
            _ => start,
        };
        let end_offset = start.offset + text[range.clone()].chars().count();
        Self::new(
            start.line,
            start.column,
            end.line,
            end.column,
            start.offset,
            end_offset,
        )
    }
}

fn byte_of(text: &str, offset: usize) -> Option<usize> {
    let mut seen = 0;
    for (at, _) in text.char_indices() {
        if seen == offset {
            return Some(at);
        }
        seen += 1;
    }
    (seen == offset).then_some(text.len())
}

fn position(text: &str, byte: usize) -> Position {
    let before = &text[..byte];
    let line_start = before.rfind('\n').map_or(0, |at| at + 1);
    Position {
        line: 1 + before.matches('\n').count(),
        column: 1 + before[line_start..].chars().count(),
        offset: before.chars().count(),
    }
}
