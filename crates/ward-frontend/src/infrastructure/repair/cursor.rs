//! A place of a text that moves forward.

use tree_sitter::Point;

/// A place of a text that moves forward, so that the rows and columns of many places cost one
/// read of the text.
#[derive(Clone, Copy, Default)]
pub(super) struct Cursor {
    at: usize,
    row: usize,
    line_start: usize,
}

impl Cursor {
    /// The row and byte column of the byte `at` of `text`. A place before the last one asked for
    /// is read from the start.
    pub(super) fn to(&mut self, text: &str, at: usize) -> Point {
        if at < self.at {
            *self = Self::default();
        }
        let passed = &text.as_bytes()[self.at..at];
        if let Some(newline) = passed.iter().rposition(|&b| b == b'\n') {
            self.row += passed.iter().filter(|&&b| b == b'\n').count();
            self.line_start = self.at + newline + 1;
        }
        self.at = at;
        Point::new(self.row, at - self.line_start)
    }
}
