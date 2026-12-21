//! Rewrites a Flow `enum` declaration into `var Name = {}` of the same length, as `FlowEnums`
//! does, so the name stays a binding that the code after it reads, and the members, which only
//! Flow checks, are blanked.

use super::kind::Kind;
use super::stripper::Stripper;
use super::types::NONE;

/// The tokens of `enum Name of Type` before the body.
const ENUM_HEAD_WITH_TYPE: isize = 4;

const KEYWORD: &str = "enum";
const VAR: &str = "var ";

impl Stripper<'_> {
    /// Tells whether `enum Name` followed by a body or by `of Type` starts at `at`.
    pub(super) fn is_enum(&self, at: isize) -> bool {
        let t = self.t;
        if !t.is_text(at, KEYWORD) || !t.word(at + 1) || !t.same_line(at, at + 1) {
            return false;
        }
        let after_name = at + 2;
        t.is(after_name, Kind::OpenBrace) || t.is_text(after_name, "of") && t.word(after_name + 1)
    }

    /// Rewrites the enum at `at`; returns the index after it, or -1 when it has no body.
    pub(super) fn rewrite_enum(&mut self, at: isize) -> isize {
        let open = if self.t.is_text(at + 2, "of") {
            at + ENUM_HEAD_WITH_TYPE
        } else {
            at + 2
        };
        let close = if self.t.is(open, Kind::OpenBrace) {
            self.t.partner(open)
        } else {
            NONE
        };
        if close < 0 {
            return NONE;
        }
        self.blanker.blank(self.t, at + 2, open);
        self.blanker.blank(self.t, open + 1, close);
        let brace = self.t.at(open).start;
        let before = brace.checked_sub(1);
        if self.blanker.is_blank(before)
            && let Some(before) = before
        {
            self.blanker.overwrite(self.t.at(at).start, VAR);
            self.blanker.overwrite(before, "=");
        } else {
            self.blanker.blank(self.t, at, open);
        }
        close + 1
    }
}
