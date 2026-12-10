//! The words of the token scan that start a function, a class or a declaration list, as
//! `FlowWords` handles them.

use super::kind::Kind;
use super::stripper::Stripper;

fn is_declaration(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Const | Kind::Var | Kind::StrictLet | Kind::NonStrictLet
    )
}

impl Stripper<'_> {
    pub(super) fn word(&mut self, at: isize) -> isize {
        if self.t.is(self.blanker.previous(at), Kind::Dot) {
            return at + 1;
        }
        let kind = self.t.kind(at);
        if kind == Kind::Function {
            self.state.header_pending = true;
        } else if kind == Kind::Class {
            self.start_class(at);
        } else if is_declaration(kind) && self.starts_binding(at + 1) {
            self.state.start_declaration();
        } else {
            return self.other(at);
        }
        at + 1
    }

    fn other(&mut self, at: isize) -> isize {
        if self.state.at_class_header() && self.t.is_text(at, "implements") {
            return self.implements_clause(at);
        }
        if self.state.at_binding() && self.t.word(at) {
            self.state.binding_read(at + 1);
        }
        at + 1
    }

    fn starts_binding(&self, at: isize) -> bool {
        self.t.word(at) || self.t.is(at, Kind::OpenBrace) || self.t.is(at, Kind::OpenBracket)
    }

    fn start_class(&mut self, at: isize) {
        if self.t.word(at + 1) || self.t.is(at + 1, Kind::OpenBrace) {
            self.state.start_class();
        }
    }

    /// Blanks `implements A, B<T>` up to the class body.
    fn implements_clause(&mut self, at: isize) -> isize {
        let mut end = self.types.of(at + 1, false);
        while end > 0 && self.t.is(end, Kind::Comma) {
            end = self.types.of(end + 1, false);
        }
        if end > 0 {
            self.blanker.blank_through(self.t, at, end)
        } else {
            at + 1
        }
    }
}
