//! Finds where a Flow type ends, as `FlowTypes` does. A type is never built: the stripper only
//! needs the index of the token after it, or -1 when the tokens are not a type.

use super::kind::Kind;
use super::tokens::Tokens;

pub(super) const NONE: isize = -1;

/// The type reader over the tokens of one text.
#[derive(Clone, Copy)]
pub(super) struct Types<'a> {
    pub(super) t: &'a Tokens,
}

impl Types<'_> {
    /// The index after the type that starts at `from`, or -1. With `bare`, `A => B` is not read as
    /// a function type, because the `=>` belongs to an arrow function whose return type this is.
    pub(super) fn of(self, from: isize, bare: bool) -> isize {
        let checked = self.union(from, bare);
        if checked > 0 && self.t.is(checked, Kind::Extends) {
            self.conditional(checked, bare)
        } else {
            checked
        }
    }

    /// The index after a return type: a type, a guard `x is T` or `implies x is T`, and a
    /// `%checks` predicate; or -1.
    pub(super) fn return_type(self, from: isize, bare: bool) -> isize {
        let t = self.t;
        let implies = t.is_text(from, "implies") && t.word(from + 1) && t.is_text(from + 2, "is");
        let end = self.of(if implies { from + 1 } else { from }, bare);
        let guard = end > 0 && t.is_text(end, "is") && t.word(end + 1) && t.same_line(end - 1, end);
        self.predicate(if guard { self.of(end + 1, bare) } else { end })
    }

    /// `A extends B ? C : D`; without the `?` the `extends` is a bound, not ours.
    fn conditional(self, extends_at: isize, bare: bool) -> isize {
        let bound = self.union(extends_at + 1, bare);
        if bound <= 0 || !self.t.is(bound, Kind::QuestionMark) {
            return extends_at;
        }
        let when_true = self.of(bound + 1, false);
        if when_true > 0 && self.t.is(when_true, Kind::Colon) {
            self.of(when_true + 1, bare)
        } else {
            extends_at
        }
    }

    fn union(self, from: isize, bare: bool) -> isize {
        let start = if self.t.is(from, Kind::BitOr) {
            from + 1
        } else {
            from
        };
        let mut next = self.intersection(start, bare);
        while next > 0 && self.t.is(next, Kind::BitOr) {
            next = self.intersection(next + 1, bare);
        }
        next
    }

    /// The index after the list `<...>` at `from`: type arguments, or type parameters with
    /// variance, bounds and defaults; or -1.
    pub(super) fn list(self, from: isize) -> isize {
        if !self.t.is(from, Kind::LessThan) {
            return NONE;
        }
        let mut next = from + 1;
        while next > 0 && !self.t.is(next, Kind::MoreThan) {
            next = self.list_item(next);
            if next > 0 && self.t.is(next, Kind::Comma) {
                next += 1;
            } else if next > 0 && !self.t.is(next, Kind::MoreThan) {
                return NONE;
            }
        }
        if next > 0 { next + 1 } else { NONE }
    }

    /// The index after a predicate `%checks` or `%checks(...)` at `from`, or `from` itself.
    pub(super) fn predicate(self, from: isize) -> isize {
        if !self.t.is(from, Kind::Modulus) || !self.t.is_text(from + 1, "checks") {
            return from;
        }
        let after = from + 2;
        if self.t.is(after, Kind::OpenParen) && self.t.partner(after) > 0 {
            self.t.partner(after) + 1
        } else {
            after
        }
    }

    fn list_item(self, from: isize) -> isize {
        let mut next = from;
        if self.t.is(next, Kind::Plus) || self.t.is(next, Kind::Minus) {
            next += 1;
        }
        next = self.of(next, false);
        if next > 0 && (self.t.is(next, Kind::Colon) || self.t.is(next, Kind::Extends)) {
            next = self.of(next + 1, false);
        }
        if next > 0 && self.t.is(next, Kind::Assign) {
            next = self.of(next + 1, false);
        }
        next
    }

    fn intersection(self, from: isize, bare: bool) -> isize {
        let mut next = from;
        if self.t.is(next, Kind::BitAnd) {
            next += 1;
        }
        next = self.prefix(next, bare);
        while next > 0 && self.t.is(next, Kind::BitAnd) {
            next = self.prefix(next + 1, bare);
        }
        next
    }

    fn prefix(self, from: isize, bare: bool) -> isize {
        let mut at = from;
        while self.t.is(at, Kind::QuestionMark) {
            at += 1;
        }
        self.postfix(at, bare)
    }

    fn postfix(self, from: isize, bare: bool) -> isize {
        let mut next = self.primary(from, bare);
        while next > 0 && self.t.is(next, Kind::OpenBracket) && self.t.same_line(next - 1, next) {
            next = if self.t.is(next + 1, Kind::CloseBracket) {
                next + 2
            } else {
                self.after(next)
            };
        }
        next
    }
}
