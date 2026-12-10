//! Finds the statements that only exist in Flow, as `FlowStatements` does: type aliases, opaque
//! types, interfaces, `declare` forms and type-only imports and exports. Each method returns the
//! index after the statement, or -1 when the tokens are not that statement.

use super::kind::Kind;
use super::tokens::Tokens;
use super::types::{NONE, Types};

pub(super) const TYPE: &str = "type";

/// The statement reader over the tokens of one text.
#[derive(Clone, Copy)]
pub(super) struct Statements<'a> {
    pub(super) t: &'a Tokens,
    pub(super) types: Types<'a>,
}

impl Statements<'_> {
    /// Tells whether a Flow-only statement starts at `from`, and where it ends.
    pub(super) fn statement(self, from: isize) -> isize {
        let end = match self.t.text(from) {
            TYPE | "opaque" | "interface" => self.type_statement(from, false),
            "declare" => self.declare(from),
            "export" => self.exported_type(from),
            "import" => self.type_import(from),
            _ => NONE,
        };
        if end <= 0 {
            return NONE;
        }
        if self.t.is(end, Kind::SemiColon) {
            end + 1
        } else {
            end
        }
    }

    /// Tells whether the `component` declaration header starts at `from`.
    pub(super) fn is_component(self, from: isize) -> bool {
        self.t.is_text(from, "component") && self.t.word(from + 1) && self.opens_header(from + 2)
    }

    /// Tells whether the `hook` declaration header starts at `from`.
    pub(super) fn is_hook(self, from: isize) -> bool {
        self.t.is_text(from, "hook")
            && self.t.word(from + 1)
            && self.t.same_line(from, from + 1)
            && self.opens_header(from + 2)
    }

    fn opens_header(self, at: isize) -> bool {
        self.t.is(at, Kind::OpenParen) || self.t.is(at, Kind::LessThan)
    }

    fn exported_type(self, from: isize) -> isize {
        let kind = from + 1;
        let t = self.t;
        let type_like = t.is_text(kind, TYPE) && !t.is(kind + 1, Kind::Assign)
            || t.is_text(kind, "opaque") && t.is_text(kind + 1, TYPE)
            || t.is_text(kind, "interface") && t.word(kind + 1);
        if type_like {
            self.type_statement(kind, true)
        } else {
            NONE
        }
    }

    /// `import type ...` and `import typeof ...`, through the module string.
    fn type_import(self, from: isize) -> isize {
        let kind = from + 1;
        let t = self.t;
        let type_only = t.is_text(kind, TYPE) || t.is_text(kind, "typeof");
        let default_named_type = t.is_text(kind + 1, "from") && t.is(kind + 2, Kind::StringLiteral);
        if !type_only || default_named_type {
            return NONE;
        }
        let mut next = kind + 1;
        while next < t.size() && !t.is(next, Kind::StringLiteral) {
            next += 1;
        }
        if next < t.size() { next + 1 } else { NONE }
    }
}
