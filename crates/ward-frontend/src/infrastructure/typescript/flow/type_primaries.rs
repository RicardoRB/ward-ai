//! The single-token and bracketed types of the type reader, as `FlowTypePrimaries` reads them:
//! names, literals, groups and objects.

use super::kind::Kind;
use super::types::{NONE, Types};

impl Types<'_> {
    pub(super) fn primary(self, from: isize, bare: bool) -> isize {
        match self.t.kind(from) {
            Kind::OpenParen => self.parenthesized(from, bare),
            Kind::LessThan => self.generic_function(from),
            Kind::OpenBrace | Kind::OpenBracket => self.after(from),
            Kind::Multiply => from + 1,
            Kind::Minus => {
                if self.is_literal(from + 1) {
                    from + 2
                } else {
                    NONE
                }
            }
            _ => self.named(from, bare),
        }
    }

    fn is_literal(self, index: isize) -> bool {
        matches!(
            self.t.kind(index),
            Kind::StringLiteral
                | Kind::DecimalLiteral
                | Kind::HexIntegerLiteral
                | Kind::OctalIntegerLiteral
                | Kind::BinaryIntegerLiteral
                | Kind::BigDecimalIntegerLiteral
        )
    }

    /// A group, or the parameters of a function type. With `bare` the `=>` after a group belongs
    /// to an arrow function whose return type is this group.
    fn parenthesized(self, open: isize, bare: bool) -> isize {
        let close = self.t.partner(open);
        if close < open {
            return NONE;
        }
        let group = self.of(open + 1, false) == close;
        if self.t.is(close + 1, Kind::Arrow) && !(bare && group) {
            return self.of(close + 2, false);
        }
        if group { close + 1 } else { NONE }
    }

    fn named(self, from: isize, bare: bool) -> isize {
        if self.is_literal(from) {
            return from + 1;
        }
        if !self.t.word(from) {
            return NONE;
        }
        let special = self.keyword(from);
        if special != NONE {
            return special;
        }
        let next = self.arguments(self.qualified_end(from));
        if next > 0 && !bare && self.t.is(next, Kind::Arrow) {
            return self.of(next + 1, false);
        }
        next
    }

    fn qualified_end(self, from: isize) -> isize {
        let mut next = from + 1;
        if self.t.is_text(from, "typeof") && self.t.word(next) {
            next += 1;
        }
        while self.t.is(next, Kind::Dot) && self.t.word(next + 1) {
            next += 2;
        }
        next
    }

    fn arguments(self, next: isize) -> isize {
        if self.t.is(next, Kind::LessThan) && self.t.same_line(next - 1, next) {
            self.list(next)
        } else {
            next
        }
    }
}
