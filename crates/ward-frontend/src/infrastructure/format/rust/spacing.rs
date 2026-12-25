//! Decides the space between two neighbouring tokens on one line: one space or none, following
//! rustfmt's style. Inside a macro's token tree the source's own spacing is kept, except around
//! commas and brackets.

use super::kinds::{Kind, ends_operand};
use super::parse::Token;
use super::roles::Role;

const SPACE: &str = " ";
const NONE: &str = "";
const NO_SPACE_BEFORE: [Kind; 11] = [
    Kind::Comma,
    Kind::Semi,
    Kind::Postfix,
    Kind::Dot,
    Kind::AngleClose,
    Kind::PipeClose,
    Kind::Colon,
    Kind::Bang,
    Kind::AngleOpen,
    Kind::Range,
    Kind::Close,
];
const NO_SPACE_AFTER: [Kind; 10] = [
    Kind::Open,
    Kind::Dot,
    Kind::PathSeparator,
    Kind::AngleOpen,
    Kind::QualifiedOpen,
    Kind::PipeOpen,
    Kind::Prefix,
    Kind::Pound,
    Kind::Dollar,
    Kind::Range,
];

pub(super) struct Spacing<'a> {
    pub(super) tokens: &'a [Token],
    pub(super) kinds: &'a [Kind],
    pub(super) roles: &'a [Role],
}

impl Spacing<'_> {
    /// The text between a token and the one before it when they share a line: a single space or
    /// nothing, or the source's own spaces before a line comment.
    pub(super) fn gap(&self, index: usize, between: &str) -> String {
        let adjacent = between.is_empty();
        let previous = self.kinds[index - 1];
        let kind = self.kinds[index];
        if previous == Kind::Comment || kind == Kind::Comment {
            return self.comment_gap(index, between);
        }
        if self.roles[index] == Role::Macro && self.roles[index - 1] == Role::Macro {
            return self.macro_gap(index, previous, kind, adjacent).to_owned();
        }
        if self.spaced(index, previous, kind) { SPACE } else { NONE }.to_owned()
    }

    fn comment_gap(&self, index: usize, between: &str) -> String {
        if self.kinds[index] == Kind::Comment && self.tokens[index].text.starts_with("//") {
            return if between.is_empty() { SPACE } else { between }.to_owned();
        }
        keep(between.is_empty()).to_owned()
    }

    fn macro_gap(&self, index: usize, previous: Kind, kind: Kind, adjacent: bool) -> &'static str {
        if matches!(kind, Kind::Close | Kind::Comma | Kind::Semi) {
            return NONE;
        }
        if previous == Kind::Comma {
            let repetition = matches!(self.tokens[index].text.as_str(), "*" | "+" | "?");
            return if repetition && adjacent { NONE } else { SPACE };
        }
        if previous == Kind::Open { NONE } else { keep(adjacent) }
    }

    fn spaced(&self, index: usize, previous: Kind, kind: Kind) -> bool {
        if kind == Kind::Close {
            return false;
        }
        if matches!(previous, Kind::Comma | Kind::Semi) {
            return true;
        }
        if self.is_shift_or_glued(index, previous, kind) {
            return false;
        }
        if kind == Kind::Range && self.tokens[index - 1].text == "@" || self.would_join_dots(index, previous, kind) {
            return true;
        }
        if let Some(braces) = self.braces(index, previous, kind) {
            return braces;
        }
        self.general_rules(index, previous, kind)
    }

    /// A float such as `0.` before a range or a dot, and an open range before
    /// `=>`: without the space the lexer reads other tokens.
    fn would_join_dots(&self, index: usize, previous: Kind, kind: Kind) -> bool {
        let before = self.tokens[index - 1].text.as_str();
        let float = before.starts_with(|c: char| c.is_ascii_digit()) && before.ends_with('.');
        (matches!(kind, Kind::Range | Kind::Dot) && float)
            || (previous == Kind::Range && self.tokens[index].text == "=>")
    }

    fn general_rules(&self, index: usize, previous: Kind, kind: Kind) -> bool {
        if NO_SPACE_BEFORE.contains(&kind) || NO_SPACE_AFTER.contains(&previous) {
            return false;
        }
        match kind {
            Kind::PathSeparator => !ends_operand(previous),
            Kind::Open => !self.opens_like_call(index, previous),
            _ => true,
        }
    }

    fn opens_like_call(&self, index: usize, previous: Kind) -> bool {
        ends_operand(previous)
            || previous == Kind::Bang
            || previous == Kind::Keyword
            && matches!(self.tokens[index - 1].text.as_str(), "pub" | "fn" | "unsafe")
            && self.tokens[index].text == "("
    }

    /// The two `<` or the two `>` of a shift operator touch each other.
    fn is_shift_or_glued(&self, index: usize, previous: Kind, kind: Kind) -> bool {
        let text = self.tokens[index].text.as_str();
        previous == Kind::Binary
            && kind == Kind::Binary
            && (text == "<" || text == ">")
            && text == self.tokens[index - 1].text
            && self.tokens[index - 1].end == self.tokens[index].start
    }

    fn braces(&self, index: usize, previous: Kind, kind: Kind) -> Option<bool> {
        match (previous, kind) {
            (_, Kind::LeftBrace) => Some(!hugs_brace(previous)),
            (_, Kind::RightBrace) => {
                Some(previous != Kind::LeftBrace && self.roles[index] != Role::UseBrace)
            }
            (Kind::LeftBrace, _) => Some(self.roles[index - 1] != Role::UseBrace),
            _ => None,
        }
    }
}

const fn keep(adjacent: bool) -> &'static str {
    if adjacent { NONE } else { SPACE }
}

const fn hugs_brace(previous: Kind) -> bool {
    matches!(
        previous,
        Kind::Open
            | Kind::PathSeparator
            | Kind::Dollar
            | Kind::AngleOpen
            | Kind::Pound
            | Kind::Prefix
    )
}
