//! The Flow `declare` statements, as `FlowDeclares` reads them: variables, functions, classes,
//! modules and exports.

use super::kind::Kind;
use super::statements::{Statements, TYPE};
use super::types::NONE;

const DECLARE_KINDS: &[&str] = &[
    "var",
    "let",
    "const",
    "function",
    "class",
    "module",
    "export",
    TYPE,
    "opaque",
    "interface",
];

impl Statements<'_> {
    pub(super) fn declare(self, from: isize) -> isize {
        if !DECLARE_KINDS.contains(&self.t.text(from + 1)) {
            return NONE;
        }
        let mut next = from + 1;
        if self.t.is_text(next, "export") {
            next += 1;
            if self.t.is(next, Kind::Default) {
                next += 1;
            }
        }
        self.declared(next)
    }

    fn declared(self, from: isize) -> isize {
        match self.t.text(from) {
            "var" | "let" | "const" => self.variable(from),
            "function" => self.function(from),
            "class" => self.braced(from),
            "module" => self.module(from),
            TYPE | "opaque" | "interface" => self.type_statement(from, false),
            "{" => self.re_export(self.t.partner(from) + 1),
            "*" => NONE,
            _ => self.types.of(from, false),
        }
    }

    fn variable(self, from: isize) -> isize {
        let name = from + 1;
        let colon = name + 1;
        if self.t.word(name) && self.t.is(colon, Kind::Colon) {
            self.types.of(colon + 1, false)
        } else {
            NONE
        }
    }

    fn function(self, from: isize) -> isize {
        let mut next = from + 2;
        if !self.t.word(from + 1) {
            return NONE;
        }
        if self.t.is(next, Kind::LessThan) {
            next = self.types.list(next);
        }
        let close = if self.t.is(next, Kind::OpenParen) {
            self.t.partner(next)
        } else {
            NONE
        };
        if close < 0 {
            return NONE;
        }
        if !self.t.is(close + 1, Kind::Colon) {
            return close + 1;
        }
        let end = self.types.return_type(close + 2, false);
        if end > 0 { end } else { NONE }
    }

    /// A class or interface-like body: everything up to the matching brace of the first `{`.
    fn braced(self, from: isize) -> isize {
        let t = self.t;
        let mut next = from + 1;
        while next < t.size() && !t.is(next, Kind::OpenBrace) {
            let jump = if t.partner(next) > next {
                t.partner(next)
            } else {
                next
            };
            next = jump + 1;
            if t.is(next, Kind::SemiColon) {
                return NONE;
            }
        }
        if t.is(next, Kind::OpenBrace) {
            t.partner(next) + 1
        } else {
            NONE
        }
    }

    fn module(self, from: isize) -> isize {
        let dot = from + 1;
        let exports = dot + 1;
        let colon = exports + 1;
        if self.t.is(dot, Kind::Dot) && self.t.is_text(exports, "exports") {
            return if self.t.is(colon, Kind::Colon) {
                self.types.of(colon + 1, false)
            } else {
                NONE
            };
        }
        self.braced(from)
    }
}
