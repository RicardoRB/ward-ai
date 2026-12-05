//! The types that start with a contextual word or a function signature, as `FlowKeywordTypes`
//! reads them.

use super::kind::Kind;
use super::types::{NONE, Types};

impl Types<'_> {
    /// The index after the bracket that closes the one at `open`, or -1.
    pub(super) fn after(self, open: isize) -> isize {
        let close = self.t.partner(open);
        if close > open { close + 1 } else { NONE }
    }

    /// A generic function type `<T>(x: T) => R`, or one without type parameters.
    pub(super) fn generic_function(self, from: isize) -> isize {
        let params = if self.t.is(from, Kind::LessThan) {
            self.list(from)
        } else {
            from
        };
        let close = if params > 0 {
            self.t.partner(params)
        } else {
            NONE
        };
        if !self.t.is(params, Kind::OpenParen) || close < 0 {
            return NONE;
        }
        if self.t.is(close + 1, Kind::Arrow) {
            self.of(close + 2, false)
        } else {
            NONE
        }
    }

    /// The types that start with a contextual word: `interface`, `component`, `hook`, `infer`.
    pub(super) fn keyword(self, from: isize) -> isize {
        let open = self.t.is(from + 1, Kind::OpenParen) || self.t.is(from + 1, Kind::LessThan);
        match self.t.text(from) {
            "interface" => self.inline_interface(from + 1),
            "component" if open => self.component_type(from + 1),
            "hook" if open => self.generic_function(from + 1),
            "infer" if self.t.word(from + 1) => from + 2,
            _ => NONE,
        }
    }

    /// The body of `interface {...}` or `interface extends A, B {...}`.
    fn inline_interface(self, from: isize) -> isize {
        let mut next = from;
        if self.t.is(next, Kind::Extends) {
            next = self.of(next + 1, false);
            while next > 0 && self.t.is(next, Kind::Comma) {
                next = self.of(next + 1, false);
            }
        }
        if next > 0 && self.t.is(next, Kind::OpenBrace) {
            self.after(next)
        } else {
            NONE
        }
    }

    /// `component(...props: P) renders T`, with optional type parameters.
    fn component_type(self, from: isize) -> isize {
        let params = if self.t.is(from, Kind::LessThan) {
            self.list(from)
        } else {
            from
        };
        if params < 0 || !self.t.is(params, Kind::OpenParen) {
            return NONE;
        }
        let close = self.t.partner(params);
        if close < 0 {
            return NONE;
        }
        let renders = close + 1;
        if !self.t.is_text(renders, "renders") {
            return renders;
        }
        self.of(self.after_render_marker(renders), false)
    }

    /// The index of the type after `renders`, `renders?` or `renders*`.
    pub(super) fn after_render_marker(self, renders: isize) -> isize {
        let marker =
            self.t.is(renders + 1, Kind::QuestionMark) || self.t.is(renders + 1, Kind::Multiply);
        if marker { renders + 2 } else { renders + 1 }
    }
}
