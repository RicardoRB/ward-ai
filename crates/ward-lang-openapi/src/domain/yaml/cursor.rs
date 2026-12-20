//! The position in the text and the character- and line-level moves every part of the parser
//! shares: blanks, comments, line breaks, indentation and positions.

use super::parser::Parser;
use super::source::{Fail, Res};
use ward_analysis_api::domain::ir::Span;

const DOCUMENT_START: &str = "---";
const DOCUMENT_END: &str = "...";

pub(super) fn is_break(c: char) -> bool {
    c == '\n' || c == '\r'
}

pub(super) fn is_space(c: char) -> bool {
    c == ' ' || c == '\t'
}

impl Parser {
    pub(super) fn eof(&self) -> bool {
        self.pos >= self.src.chars.len()
    }

    /// The character at the position, or NUL at the end of the text.
    pub(super) fn peek(&self) -> char {
        self.char_at(self.pos)
    }

    /// The character at `offset`, or NUL outside the text.
    pub(super) fn char_at(&self, offset: usize) -> char {
        self.src.chars.get(offset).copied().unwrap_or('\0')
    }

    pub(super) fn fail(&self, message: &str, offset: usize) -> Fail {
        Fail::new(message, offset)
    }

    pub(super) fn starts_with(&self, text: &str, at: usize) -> bool {
        text.chars().enumerate().all(|(index, c)| self.char_at(at + index) == c)
            && at + text.chars().count() <= self.src.chars.len()
    }

    /// The text between two offsets.
    pub(super) fn slice(&self, from: usize, to: usize) -> String {
        self.src.chars[from..to].iter().collect()
    }

    pub(super) fn span(&self, from: usize, to: usize) -> Span {
        self.src.span(from, to)
    }
}

/// Testing the position in a line.
impl Parser {
    /// Tells whether the character ends a token: a space, tab, line break or the end of the text.
    pub(super) fn is_blank_at(&self, offset: usize) -> bool {
        offset >= self.src.chars.len() || is_space(self.char_at(offset)) || is_break(self.char_at(offset))
    }

    /// Tells whether the character before `offset` is blank; false at the start of the text.
    pub(super) fn is_blank_before(&self, offset: usize) -> bool {
        offset > 0 && self.is_blank_at(offset - 1)
    }

    /// The number of characters between the start of the line and the cursor.
    pub(super) fn indent(&self) -> isize {
        (self.pos - self.src.line_start(self.pos)) as isize
    }

    pub(super) fn at_line_end(&self) -> bool {
        self.eof() || is_break(self.peek())
    }

    /// Tells whether a document marker (`---` or `...`) starts the line at the cursor.
    pub(super) fn at_document_marker(&self) -> bool {
        self.indent() == 0
            && (self.starts_with(DOCUMENT_START, self.pos) || self.starts_with(DOCUMENT_END, self.pos))
            && self.is_blank_at(self.pos + DOCUMENT_START.len())
    }
}

/// Skipping blanks and breaks.
impl Parser {
    pub(super) fn skip_spaces(&mut self) {
        while is_space(self.peek()) {
            self.pos += 1;
        }
    }

    /// Moves past the spaces and an optional comment and tells whether the line is then over.
    pub(super) fn skip_to_line_end(&mut self) -> bool {
        self.skip_spaces();
        if self.peek() == '#' && (self.pos == 0 || self.is_blank_at(self.pos - 1)) {
            while !self.at_line_end() {
                self.pos += 1;
            }
        }
        self.at_line_end()
    }

    /// Moves past the line break at the cursor, if any.
    pub(super) fn skip_break(&mut self) {
        if self.peek() == '\r' && self.char_at(self.pos + 1) == '\n' {
            self.pos += 2;
        } else if is_break(self.peek()) {
            self.pos += 1;
        }
    }

    /// Moves to the first character of the next line with content, past blank lines, comments and
    /// the indentation. A tab in that indentation is a syntax error.
    pub(super) fn skip_blank(&mut self) -> Res<()> {
        while !self.eof() {
            self.skip_to_line_end();
            if !is_break(self.peek()) {
                break;
            }
            self.skip_break();
        }
        if self.eof() {
            return Ok(());
        }
        let tab = (self.src.line_start(self.pos)..self.pos).find(|&at| self.src.chars[at] == '\t');
        match tab {
            Some(at) => Err(self.fail("tab characters cannot indent a line", at)),
            None => Ok(()),
        }
    }
}
