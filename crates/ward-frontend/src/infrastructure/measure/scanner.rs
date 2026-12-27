//! Reads the text once, keeping only the open brackets, and reports each place where the text can
//! be cut between two statements, elements or operands.

use super::blocks::Blocks;
use super::level::Level;
use super::literals::{comment_end, literal_end, regex_end};
use super::syntax::{Literals, Syntax};

mod brackets;
mod closers;
mod context;
mod directives;
mod lines;
mod tokens;

pub(super) use context::Context;

/// What kind of place a cut is at; a lesser rank is a better place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Rank {
    /// Between two statements.
    Statement,
    /// Between two elements of a `(` or `[` list.
    Element,
    /// At a comma inside braces, which may stand in a generic type.
    BraceElement,
    /// At a binary operator.
    Operator,
    /// Before the `.` of a member.
    Member,
}

/// One place where the text can be cut.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cut {
    /// Where the piece before the cut ends.
    pub(super) end: usize,
    /// Where the piece after it begins: later than `end` when a separator is left out.
    pub(super) resume: usize,
    pub(super) rank: Rank,
}

/// What the last token was, which tells a sign's meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Previous {
    Nothing,
    /// A name, a literal or a closing bracket: a sign after it takes it as its left operand.
    Operand,
    /// A keyword after which a value stands.
    Keyword,
    Sign(u8),
}

pub(super) struct Scanner<'a> {
    text: &'a str,
    syntax: Syntax,
    at: usize,
    levels: Vec<Level>,
    blocks: Blocks,
    previous: Previous,
    /// Whether the brackets do not match, or a construct makes pieces unsafe.
    broken: bool,
}

impl<'a> Scanner<'a> {
    pub(super) fn new(text: &'a str, syntax: Syntax) -> Self {
        Self {
            text,
            syntax,
            at: 0,
            levels: vec![Level::file()],
            blocks: Blocks::default(),
            previous: Previous::Nothing,
            broken: false,
        }
    }

    /// The next place where the text can be cut, or none at its end.
    pub(super) fn next_cut(&mut self) -> Option<Cut> {
        while self.at < self.text.len() && !self.broken {
            if let Some(cut) = self.step() {
                return Some(cut);
            }
        }
        None
    }

    /// Where the scan stands.
    pub(super) fn position(&self) -> usize {
        self.at
    }

    /// How deeply the current place is nested.
    pub(super) fn depth(&self) -> usize {
        self.levels.len() - 1 + self.blocks.depth()
    }

    /// Whether the whole text was read and its brackets did not match.
    pub(super) fn broken(&self) -> bool {
        self.broken || (self.at >= self.text.len() && self.levels.len() > 1)
    }

    fn level(&mut self) -> &mut Level {
        let last = self.levels.len() - 1;
        &mut self.levels[last]
    }

    fn step(&mut self) -> Option<Cut> {
        let bytes = self.text.as_bytes();
        let byte = bytes[self.at];
        if byte == b'\n' {
            return self.line_break();
        }
        if byte.is_ascii_whitespace() {
            self.at += 1;
        } else if let Some(end) = comment_end(bytes, self.at, self.syntax.literals) {
            self.at = end;
        } else if byte == b'#' && self.has_directives() && self.starts_its_line() {
            self.directive();
        } else if let Some(end) = self.literal(byte) {
            self.at = end;
            self.previous = Previous::Operand;
        } else {
            return self.code(byte);
        }
        None
    }

    fn literal(&self, byte: u8) -> Option<usize> {
        let bytes = self.text.as_bytes();
        let inside_name = self.at > 0 && tokens::is_name(bytes[self.at - 1]);
        if byte.is_ascii_alphabetic() && inside_name {
            return None;
        }
        let regex = byte == b'/'
            && self.syntax.literals == Literals::Ecma
            && !matches!(self.previous, Previous::Operand | Previous::Sign(b'<'));
        if regex {
            return regex_end(bytes, self.at);
        }
        literal_end(bytes, self.at, self.syntax.literals)
    }
}

#[cfg(test)]
mod tests;
