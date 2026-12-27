//! What must stand around the text of a piece so that it parses: the heads of the brackets and
//! blocks that are open at a cut, and what closes them.

use super::{Rank, Scanner};
use crate::infrastructure::measure::level::{Block, Level};
use crate::infrastructure::measure::syntax::Layout;

/// A name that can stand for the receiver of a member cut from its statement.
pub(super) const RECEIVER: &str = "w";

/// A value that can stand for the operand after a cut at an operator.
pub(super) const OPERAND: &str = "0";

/// The surroundings of one place of the text.
#[derive(Debug, Default, Clone)]
pub(crate) struct Context {
    /// What stands before the piece that begins here.
    pub(super) head: String,
    /// What the first operand of that piece needs before it.
    pub(super) lead: String,
    /// What stands after the piece that ends here.
    pub(super) tail: String,
    /// What the head and lead need in the place of a piece, to parse on their own.
    filler: String,
}

impl Context {
    /// The text of the piece that holds `body` and ends where `end` is.
    pub(crate) fn around(&self, body: &str, end: &Context) -> String {
        [&self.head, &self.lead, body, "\n", &end.tail].concat()
    }

    /// The head and the tail of this place with nothing between them.
    pub(crate) fn skeleton(&self) -> String {
        [&self.head, &self.lead, &self.filler, "\n", &self.tail].concat()
    }

    /// The skeleton with a value inside its innermost `(`, when it has nothing there.
    pub(crate) fn filled_skeleton(&self) -> Option<String> {
        let empty = self.filler.is_empty() && self.lead.is_empty() && self.tail.starts_with(')');
        empty.then(|| [&self.head, OPERAND, "\n", &self.tail].concat())
    }
}

impl Scanner<'_> {
    /// The bytes of the heads that a piece beginning here would repeat.
    pub(crate) fn head_bytes(&self) -> usize {
        let brackets: usize = self
            .levels
            .windows(2)
            .map(|pair| {
                let bracket = (pair[1].at + 1).saturating_sub(pair[0].start + pair[0].elided_bytes);
                if pair[1].is_condition() { pair[1].directives.len() } else { bracket }
            })
            .sum();
        let lead = self.levels.last().map_or(0, |level| {
            level.assigned.or(level.keyed).map_or(0, |end| end.saturating_sub(level.start))
        });
        brackets + lead + self.blocks.head_bytes()
    }

    /// The surroundings of the cut of `rank` that the scan has just reported.
    pub(crate) fn context(&self, rank: Rank) -> Context {
        let lead = self.lead(rank);
        let mut head = String::new();
        self.blocks.heads(&mut head);
        for pair in self.levels.windows(2) {
            self.bracket_head(&pair[0], &pair[1], &mut head);
        }
        let mut tail = self.statement_end(rank);
        self.levels.windows(2).rev().for_each(|pair| self.closer(&pair[0], &pair[1], &mut tail));
        self.python_statement_end(&mut tail);
        self.blocks.tails(&mut tail);
        let filler = self.filler(rank);
        Context { head, lead, tail, filler }
    }

    /// The statement's beginning up to its `=` or `return`, for a piece that begins at one of its
    /// operands.
    fn lead(&self, rank: Rank) -> String {
        if !matches!(rank, Rank::Operator | Rank::Member) {
            return String::new();
        }
        let level = &self.levels[self.levels.len() - 1];
        let mut lead = level.assigned.or(level.keyed).map_or_else(String::new, |end| {
            let mut lead = self.head_text(level, level.start, end);
            lead.push(' ');
            lead
        });
        if rank == Rank::Member {
            lead.push_str(RECEIVER);
        }
        lead
    }

    /// The text from `from` to `to` of the statement of `level`, without the insides of its blocks.
    fn head_text(&self, level: &Level, from: usize, to: usize) -> String {
        let start = self.next_code(from).min(to);
        let start = self.line_start_if_indented(start, level);
        let mut text = String::new();
        let mut at = start;
        for &(open, close) in &level.elided {
            if open >= at && close <= to {
                text.push_str(&self.text[at..open]);
                at = close;
            }
        }
        text.push_str(&self.text[at..to]);
        text
    }

    /// Python's head of a statement outside brackets keeps its indentation.
    fn line_start_if_indented(&self, start: usize, level: &Level) -> usize {
        if self.syntax.layout != Layout::Indented || level.open != 0 {
            return start;
        }
        self.text[..start].rfind('\n').map_or(0, |newline| newline + 1)
    }

    /// The head of the bracket that opened `level` inside `parent`.
    fn bracket_head(&self, parent: &Level, level: &Level, head: &mut String) {
        if level.is_condition() {
            head.push('\n');
            head.push_str(&level.directives);
            return;
        }
        let text = self.head_text(parent, parent.start, level.at + 1);
        let labelled = text.starts_with("case") || text.starts_with("default");
        if parent.block == Block::Switch && !labelled {
            head.push_str("default:\n");
        }
        head.push_str(&text);
        if level.block == (Block::Enum { members: true }) {
            head.push(';');
        }
        let innermost = self.levels.last().is_some_and(|last| last.at == level.at);
        if level.block == Block::Switch && innermost && !self.a_label_follows() {
            head.push_str("default:\n");
        }
    }

    fn a_label_follows(&self) -> bool {
        let next = &self.text[self.next_code(self.at)..];
        next.starts_with("case") || next.starts_with("default") || next.starts_with('}')
    }
}
