//! The conditional lines of C# and Swift. An `#if` is a level like a bracket: its lines stand in
//! the head of every piece that is cut inside it.

use super::{Previous, Scanner};
use crate::infrastructure::measure::level::Level;
use crate::infrastructure::measure::literals::find;
use crate::infrastructure::measure::syntax::Literals;

impl Scanner<'_> {
    pub(super) fn has_directives(&self) -> bool {
        matches!(self.syntax.literals, Literals::CSharp | Literals::Swift)
    }

    pub(super) fn starts_its_line(&self) -> bool {
        let before = &self.text[..self.at];
        let line = before.rfind('\n').map_or(0, |newline| newline + 1);
        before[line..].trim().is_empty()
    }

    /// Reads the directive line that starts here, when it is one. A C# file that defines symbols
    /// is read whole, since a later piece would not know them.
    pub(super) fn directive(&mut self) {
        let end = find(self.text.as_bytes(), self.at, b"\n").unwrap_or(self.text.len());
        let text = self.text;
        let line = &text[self.at..end];
        let rest = line[1..].trim_start();
        let word = rest.split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or_default();
        match word {
            "if" => self.open_condition(line, end),
            "else" | "elif" | "elseif" => self.next_branch(line, end),
            "endif" => self.close_condition(end),
            "define" | "undef" => self.broken = true,
            "region" | "endregion" | "pragma" | "warning" | "error" | "nullable" | "line" => {}
            // Swift's `#expect(...)` and its like are code.
            _ => {
                self.at += 1;
                return;
            }
        }
        self.at = end;
    }

    fn open_condition(&mut self, line: &str, end: usize) {
        let level = Level {
            open: b'#',
            at: self.at,
            start: end,
            directives: format!("{line}\n"),
            statements: self.level().statements,
            ..Level::default()
        };
        self.levels.push(level);
        self.previous = Previous::Nothing;
    }

    fn next_branch(&mut self, line: &str, end: usize) {
        let level = self.level();
        if !level.is_condition() {
            self.broken = true;
            return;
        }
        level.directives.push_str(line);
        level.directives.push('\n');
        level.begin(end);
        self.previous = Previous::Nothing;
    }

    fn close_condition(&mut self, end: usize) {
        if !self.level().is_condition() {
            self.broken = true;
            return;
        }
        let at = self.levels.pop().map_or(end, |condition| condition.at);
        // A condition in the middle of a statement, as around one more base type, is part of
        // its head.
        let start = self.level().start;
        if self.text[start..at].trim().is_empty() {
            self.level().begin(end);
            self.previous = Previous::Nothing;
        }
    }
}
