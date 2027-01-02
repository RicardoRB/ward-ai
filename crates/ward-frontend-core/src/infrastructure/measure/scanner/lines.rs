//! Line breaks: where one ends a statement and where Python's blocks open and close.

use super::{Cut, Previous, Rank, Scanner};
use crate::infrastructure::measure::blocks::CLAUSES;
use crate::infrastructure::measure::level::Level;
use crate::infrastructure::measure::literals::comment_end;
use crate::infrastructure::measure::syntax::Layout;

/// The words that go on with the statement before them.
const CONTINUING: [&str; 10] =
    ["else", "catch", "finally", "where", "as", "from", "in", "instanceof", "extends", "implements"];

/// The signs that, at the end of a line, say that the statement goes on.
const OPEN_ENDS: &[u8] = b"=+-*/%&|^!~,.:?<([{@\\";

/// The signs that, at the start of a line, say that it goes on with the line before.
const LINE_JOINS: &[u8] = b".?:&|+-*/=<>{),";

impl Scanner<'_> {
    /// The next byte after `at` that is neither blank nor in a comment.
    pub(super) fn next_code(&self, mut at: usize) -> usize {
        let bytes = self.text.as_bytes();
        while at < bytes.len() {
            if bytes[at].is_ascii_whitespace() {
                at += 1;
            } else if let Some(end) = comment_end(bytes, at, self.syntax.literals) {
                at = end;
            } else {
                break;
            }
        }
        at
    }

    pub(super) fn word_at(&self, at: usize) -> &str {
        let rest = &self.text[at..];
        let end = rest.bytes().position(|byte| !super::tokens::is_name(byte)).unwrap_or(rest.len());
        &rest[..end]
    }

    /// Whether the next word goes on with the statement that has just ended, or with the block
    /// `closed`.
    pub(super) fn continued_by_clause(&self, closed: Option<&Level>) -> bool {
        let word = self.word_at(self.next_code(self.at));
        let loop_end = word == "while" && closed.is_some_and(|level| level.tail.starts_with("while"));
        loop_end || CONTINUING.contains(&word)
    }

    /// Whether what follows the `}` of `closed` begins a new statement.
    pub(super) fn a_statement_follows(&self, closed: &Level) -> bool {
        let next = self.next_code(self.at);
        let first = self.text.as_bytes().get(next).copied();
        let begins = first.is_none_or(|byte| super::tokens::is_name(byte) || b"@#{}[".contains(&byte));
        begins && !self.continued_by_clause(Some(closed))
    }

    pub(super) fn line_break(&mut self) -> Option<Cut> {
        let at = self.at;
        self.at += 1;
        match self.syntax.layout {
            Layout::Terminated => None,
            Layout::Lines => self.statement_line(),
            Layout::Indented => self.indented_line(at),
        }
    }

    /// Whether the line that starts here goes on with the one before it.
    fn line_goes_on(&self) -> bool {
        let next = self.next_code(self.at);
        let first = self.text.as_bytes().get(next).copied();
        first.is_some_and(|byte| LINE_JOINS.contains(&byte))
            || CONTINUING.contains(&self.word_at(next))
            || self.accessor_at(next)
    }

    /// Whether an accessor of the property before, such as Kotlin's `private set`, starts at
    /// `at`.
    fn accessor_at(&self, mut at: usize) -> bool {
        if ["private", "protected", "internal", "public"].contains(&self.word_at(at)) {
            at = self.next_code(at + self.word_at(at).len());
        }
        let word = self.word_at(at);
        if word == "constructor" {
            return true;
        }
        let rest = self.text[at + word.len()..].trim_start_matches([' ', '\t']);
        matches!(word, "get" | "set") && rest.starts_with(['(', '\n', '\r'])
    }

    fn statement_line(&mut self) -> Option<Cut> {
        let open = matches!(self.previous, Previous::Sign(byte) if OPEN_ENDS.contains(&byte));
        if open || !self.level().statements || self.line_goes_on() {
            return None;
        }
        let end = self.at;
        self.level().begin(end);
        self.previous = Previous::Nothing;
        Some(Cut { end, resume: end, rank: Rank::Statement })
    }

    /// The indentation of the line that holds `at`.
    fn indent_of(&self, at: usize) -> usize {
        let line = self.text[..at].rfind('\n').map_or(0, |newline| newline + 1);
        self.text[line..].bytes().take_while(|&byte| byte == b' ' || byte == b'\t').count()
    }

    fn indented_line(&mut self, newline: usize) -> Option<Cut> {
        let joined = self.levels.len() > 1 || self.previous == Previous::Sign(b'\\');
        if joined || self.previous == Previous::Nothing {
            return None;
        }
        let start = self.level().start;
        let head = start + self.text[start..newline].len() - self.text[start..newline].trim_start().len();
        let block = self.previous == Previous::Sign(b':');
        let decorated = self.text.as_bytes().get(head) == Some(&b'@');
        if block {
            let line = self.text[..head].rfind('\n').map_or(0, |found| found + 1);
            self.blocks.enter(self.indent_of(head), self.text[line..newline].trim_end());
        }
        let next = self.next_code(self.at);
        let word = self.word_at(next);
        let clause = CLAUSES.contains(&word);
        if next < self.text.len() {
            self.blocks.close(self.indent_of(next));
        }
        let end = self.at;
        self.level().begin(end);
        self.previous = Previous::Nothing;
        (!block && !decorated && !clause).then_some(Cut { end, resume: end, rank: Rank::Statement })
    }
}
