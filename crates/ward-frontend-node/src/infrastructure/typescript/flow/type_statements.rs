//! The Flow statements that declare a type, as `FlowTypeStatements` reads them: aliases, opaque
//! types and interfaces.

use super::kind::Kind;
use super::statements::{Statements, TYPE};
use super::types::NONE;

impl Statements<'_> {
    /// `type A = T`, `type {A} from 'x'`, `opaque type A: S = T`, interfaces.
    pub(super) fn type_statement(self, from: isize, exported: bool) -> isize {
        match self.t.text(from) {
            TYPE => self.alias(from, exported),
            "opaque" => {
                if self.t.is_text(from + 1, TYPE) {
                    self.opaque(from + 1)
                } else {
                    NONE
                }
            }
            _ => {
                if self.t.word(from + 1) {
                    self.interface_body(from + 1)
                } else {
                    NONE
                }
            }
        }
    }

    fn alias(self, from: isize, exported: bool) -> isize {
        let t = self.t;
        let next = from + 1;
        if exported && t.is(next, Kind::OpenBrace) {
            return self.re_export(t.partner(next) + 1);
        }
        if exported && t.is(next, Kind::Multiply) {
            return self.re_export(next + 1);
        }
        if !t.word(next) || !t.same_line(from, next) {
            return NONE;
        }
        let after_params = self.after_parameters(next + 1);
        if t.is(after_params, Kind::Assign) {
            self.types.of(after_params + 1, false)
        } else {
            NONE
        }
    }

    /// The index after the type parameters at `at`, or `at` when there are none.
    fn after_parameters(self, at: isize) -> isize {
        if self.t.is(at, Kind::LessThan) {
            self.types.list(at)
        } else {
            at
        }
    }

    pub(super) fn re_export(self, after: isize) -> isize {
        if self.t.is_text(after, "from") && self.t.is(after + 1, Kind::StringLiteral) {
            after + 2
        } else {
            after
        }
    }

    fn opaque(self, type_keyword: isize) -> isize {
        let name = type_keyword + 1;
        if !self.t.word(name) {
            return NONE;
        }
        let mut next = self.after_parameters(name + 1);
        if next > 0 && self.t.is(next, Kind::Colon) {
            next = self.types.of(next + 1, false);
        }
        if next > 0 && self.t.is(next, Kind::Assign) {
            next = self.types.of(next + 1, false);
        }
        next
    }

    fn interface_body(self, name: isize) -> isize {
        let mut next = self.after_parameters(name + 1);
        if next > 0 && self.t.is(next, Kind::Extends) {
            next = self.types.of(next + 1, false);
            while next > 0 && self.t.is(next, Kind::Comma) {
                next = self.types.of(next + 1, false);
            }
        }
        if next > 0 && self.t.is(next, Kind::OpenBrace) {
            self.t.partner(next) + 1
        } else {
            NONE
        }
    }
}
