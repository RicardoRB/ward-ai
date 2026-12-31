//! The byte of each code point of a file, built once for all the matches of the file.

use std::cell::OnceCell;
use std::ops::Range;
use ward_analysis_api::domain::ir::Span;

pub(super) struct Offsets<'a> {
    text: &'a str,
    bytes: OnceCell<Vec<usize>>,
}

impl<'a> Offsets<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        Self { text, bytes: OnceCell::new() }
    }

    pub(super) fn text(&self) -> &'a str {
        self.text
    }

    pub(super) fn byte(&self, offset: usize) -> Option<usize> {
        self.bytes.get_or_init(|| self.text.char_indices().map(|(at, _)| at).chain([self.text.len()]).collect()).get(offset).copied()
    }

    pub(super) fn range(&self, span: &Span) -> Option<Range<usize>> {
        Some(self.byte(span.start_offset())?..self.byte(span.end_offset())?)
    }
}
