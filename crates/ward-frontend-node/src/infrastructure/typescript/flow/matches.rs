//! Rewrites Flow `match` expressions and statements into JavaScript of the same length, as
//! `FlowMatches` does. The patterns and guards of the arms are blanked, because they bind and
//! test but run nothing; the scrutinee and the arm bodies stay.
//!
//! A `match` expression becomes an array literal of the scrutinee and the arm values, and a
//! `match` statement becomes an `if` over the scrutinee whose block holds one labelled block per
//! arm.

use super::kind::Kind;
use super::stripper::Stripper;
use super::types::NONE;

const KEYWORD: &str = "match";
const IF_HEADER: &str = "if   ";
const ARRAY_OPEN: &str = "[    ";
const LABEL: &str = "_";

/// Words that start a statement, so a block after `match(x)` is not a list of arms.
const STATEMENT_WORDS: &[&str] = &[
    "return", "throw", "if", "for", "while", "do", "switch", "try", "break", "continue",
    "function", "class", "async", "await", "yield", "new", "delete", "import", "export",
    "debugger",
];

/// One arm of a match: the first token of its pattern, its `=>`, and the index after its body.
#[derive(Clone, Copy)]
struct Arm {
    pattern: isize,
    arrow: isize,
    body_end: isize,
}

impl Stripper<'_> {
    /// Rewrites the match that starts at `at`, if there is one, and returns the index to continue
    /// the scan at, or -1 when the tokens are not a match.
    pub(super) fn rewrite_match(&mut self, at: isize, statement: bool, in_class: bool) -> isize {
        if !self.starts_match(at, in_class) {
            return NONE;
        }
        let open = self.t.partner(at + 1) + 1;
        let close = if self.t.is(open, Kind::OpenBrace) {
            self.t.partner(open)
        } else {
            NONE
        };
        if close < 0 {
            return NONE;
        }
        let arms = self.arms(open, close);
        let Some(first) = arms.first() else {
            return NONE;
        };
        if statement && self.t.is(first.arrow + 1, Kind::OpenBrace) {
            self.as_statement(at, &arms);
        } else {
            self.as_expression(at, open, close, &arms);
        }
        for arm in &arms {
            self.jumps.insert(arm.pattern, arm.arrow + 1);
        }
        at + 1
    }

    /// Whether `match (` starts at `at` and is not a member or method named match.
    fn starts_match(&self, at: isize, in_class: bool) -> bool {
        let previous = self.blanker.previous(at);
        let member =
            self.t.is(previous, Kind::Dot) || self.t.is(previous, Kind::Function) || in_class;
        self.t.is_text(at, KEYWORD) && self.t.is(at + 1, Kind::OpenParen) && !member
    }

    fn as_statement(&mut self, at: isize, arms: &[Arm]) {
        self.blanker.overwrite(self.t.at(at).start, IF_HEADER);
        for arm in arms {
            self.blanker.blank(self.t, arm.pattern, arm.arrow + 1);
            self.blanker.overwrite(self.t.at(arm.pattern).start, LABEL);
            self.blanker.overwrite(self.t.at(arm.arrow).start, ":");
            if self.t.is(arm.body_end, Kind::Comma) {
                self.blanker.blank(self.t, arm.body_end, arm.body_end + 1);
            }
        }
    }

    fn as_expression(&mut self, at: isize, open: isize, close: isize, arms: &[Arm]) {
        self.blanker.overwrite(self.t.at(at).start, ARRAY_OPEN);
        self.blanker.overwrite(self.t.at(open).start, ",");
        self.blanker.overwrite(self.t.at(close).start, "]");
        for arm in arms {
            self.blanker.blank(self.t, arm.pattern, arm.arrow + 1);
        }
    }

    /// The arms between the braces, or none when the tokens do not read as arms.
    fn arms(&self, open: isize, close: isize) -> Vec<Arm> {
        let mut arms = Vec::new();
        let mut index = open + 1;
        while index < close {
            let arrow = self.arm_arrow(index, close);
            if arrow < 0 || STATEMENT_WORDS.contains(&self.t.text(index)) {
                return Vec::new();
            }
            let body_end = self.body_end(arrow + 1, close);
            arms.push(Arm {
                pattern: index,
                arrow,
                body_end,
            });
            index = if self.t.is(body_end, Kind::Comma) {
                body_end + 1
            } else {
                body_end
            };
        }
        arms
    }

    /// The index of the `=>` that ends the pattern at `from`, or -1.
    fn arm_arrow(&self, from: isize, close: isize) -> isize {
        let mut index = from;
        while index < close && !self.t.is(index, Kind::Arrow) {
            index = self.skip_pair(index);
        }
        if index > from && index < close {
            index
        } else {
            NONE
        }
    }

    /// The index after a body: a block, or an expression up to a comma.
    fn body_end(&self, from: isize, close: isize) -> isize {
        if self.t.is(from, Kind::OpenBrace) && self.t.partner(from) > from {
            return self.t.partner(from) + 1;
        }
        let mut index = from;
        while index < close && !self.t.is(index, Kind::Comma) {
            index = self.skip_pair(index);
        }
        index
    }

    fn skip_pair(&self, index: isize) -> isize {
        let partner = self.t.partner(index);
        if partner > index {
            partner + 1
        } else {
            index + 1
        }
    }
}
