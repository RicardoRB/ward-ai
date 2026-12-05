//! Blanks the `type X` and `typeof X` specifiers of `import {...} from`, as
//! `FlowImportSpecifiers` does.

use super::kind::Kind;
use super::stripper::Stripper;

impl Stripper<'_> {
    /// Blanks the typed specifiers of the `import` at `at`, if it has braces.
    pub(super) fn blank_import_specifiers(&mut self, at: isize) {
        let open = self.specifier_braces(at);
        if open < 0 {
            return;
        }
        let close = self.t.partner(open);
        let mut index = open + 1;
        while index < close {
            let t = self.t;
            let typed = (t.is_text(index, "type") || t.is_text(index, "typeof"))
                && t.word(index + 1)
                && !t.is_text(index + 1, "as");
            index = if typed {
                self.blank_specifier(index)
            } else {
                self.after_comma(index, close)
            };
        }
    }

    /// The index of the brace of `import {...}` or of `import Name, {...}`, or -1.
    fn specifier_braces(&self, at: isize) -> isize {
        if self.t.is(at + 1, Kind::OpenBrace) {
            return at + 1;
        }
        let comma = at + 2;
        let after_default = self.t.word(at + 1)
            && self.t.is(comma, Kind::Comma)
            && self.t.is(comma + 1, Kind::OpenBrace);
        if after_default { comma + 1 } else { -1 }
    }

    fn blank_specifier(&mut self, start: isize) -> isize {
        let mut end = start + 2;
        if self.t.is_text(end, "as") && self.t.word(end + 1) {
            end += 2;
        }
        if self.t.is(end, Kind::Comma) {
            end += 1;
        } else if self.t.is(start - 1, Kind::Comma) {
            self.blanker.blank(self.t, start - 1, start);
        }
        self.blanker.blank(self.t, start, end);
        end
    }

    fn after_comma(&self, from: isize, close: isize) -> isize {
        let mut index = from;
        while index < close && !self.t.is(index, Kind::Comma) {
            let partner = self.t.partner(index);
            index = partner.max(index) + 1;
        }
        index + 1
    }
}
