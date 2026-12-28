//! What stands after a piece: the end of its cut statement, the closing brackets with what they
//! need, and the value that stands for what was cut away.

use super::context::{OPERAND, RECEIVER};
use super::{Rank, Scanner};
use crate::infrastructure::measure::level::Level;
use crate::infrastructure::measure::syntax::Layout;

/// The words that begin a Python statement with a block.
const COMPOUND: [&str; 9] = ["if", "elif", "while", "for", "with", "def", "class", "async", "match"];

impl Scanner<'_> {
    /// What ends the statement that is cut between two of its operands.
    pub(super) fn statement_end(&self, rank: Rank) -> String {
        let cut_short = matches!(rank, Rank::Operator | Rank::Member)
            && self.syntax.layout == Layout::Terminated
            && self.levels.last().is_some_and(|level| level.statements);
        if cut_short { ";".to_owned() } else { String::new() }
    }

    /// What closes `level` inside `parent`. A block that is part of an assigned or returned
    /// value needs the `;` of its statement, where line breaks do not end one.
    pub(super) fn closer(&self, parent: &Level, level: &Level, tail: &mut String) {
        if level.is_condition() {
            tail.push_str("\n#endif\n");
            return;
        }
        tail.push(level.closing());
        tail.push_str(level.tail);
        if level.open == b'(' && parent.bodied && self.syntax.layout != Layout::Indented {
            tail.push_str("{}");
        }
        self.annotated_declaration(parent, tail);
        if self.syntax.layout == Layout::Terminated && parent.statements && parent.assigned.is_some() {
            tail.push(';');
        }
    }

    /// An annotation or decorator that is cut inside its arguments needs something to stand on.
    fn annotated_declaration(&self, parent: &Level, tail: &mut String) {
        let annotation = self.syntax.layout != Layout::Indented
            && parent.statements
            && self.text[self.next_code(parent.start)..].starts_with('@');
        if annotation {
            tail.push_str(if parent.open == 0 { " class w{}" } else { " w(){}" });
        }
    }

    /// Python's decorators and compound statements need more than their closing brackets.
    pub(super) fn python_statement_end(&self, tail: &mut String) {
        if self.syntax.layout != Layout::Indented || self.levels.len() == 1 {
            return;
        }
        let start = self.next_code(self.levels[0].start);
        let line = self.text[..start].rfind('\n').map_or(0, |newline| newline + 1);
        let indent = &self.text[line..start];
        let word = self.word_at(start);
        if self.text[start..].starts_with('@') {
            tail.push_str(&format!("\n{indent}def {RECEIVER}():\n{indent} pass"));
        } else if COMPOUND.contains(&word) {
            tail.push_str(&format!(":\n{indent} pass"));
        }
    }

    pub(super) fn filler(&self, rank: Rank) -> String {
        match rank {
            Rank::Operator => OPERAND.to_owned(),
            Rank::Member => String::new(),
            _ if self.levels.len() > 1 => String::new(),
            _ => self.blocks.empty_body().unwrap_or_default(),
        }
    }
}
