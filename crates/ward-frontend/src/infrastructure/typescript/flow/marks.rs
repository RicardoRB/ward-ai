//! The punctuation of the token scan that starts or ends Flow syntax, as `FlowMarks` handles it:
//! `:`, `?`, `<`, `as`, `+`, `-`, `,` and `;`.

use super::kind::Kind;
use super::state::FrameKind;
use super::stripper::Stripper;

impl Stripper<'_> {
    pub(super) fn colon(&mut self, at: isize) -> isize {
        if at == self.state.annotation_at {
            return self.annotation(at);
        }
        let previous = self.blanker.previous(at);
        if previous >= 0 && self.t.kind(previous) == Kind::JsxIdentifier {
            return at + 1;
        }
        let word = self.t.word(previous) || self.t.is(previous, Kind::CloseBracket);
        let receiver = self.state.top_kind() == FrameKind::Params && self.receiver(previous);
        let frame = self.state.top();
        if frame.ternaries > 0 {
            frame.ternaries -= 1;
            return at + 1;
        }
        let typed = matches!(frame.kind, FrameKind::Params | FrameKind::Paren)
            || frame.kind == FrameKind::Class && word;
        if receiver {
            self.receiver_annotation(previous, at)
        } else if typed {
            self.annotation(at)
        } else {
            at + 1
        }
    }

    /// `this` as the first parameter: Flow's annotation of the receiver, not a parameter.
    fn receiver(&self, previous: isize) -> bool {
        self.t.is(previous, Kind::This) && self.t.is(self.blanker.previous(previous), Kind::OpenParen)
    }

    /// Blanks `this: T` and the comma after it, so the parameters that follow stay as written.
    fn receiver_annotation(&mut self, this: isize, colon: isize) -> isize {
        let end = self.types.of(colon + 1, false);
        if end <= 0 {
            return colon + 1;
        }
        let through = if self.t.is(end, Kind::Comma) { end + 1 } else { end };
        self.blanker.blank_through(self.t, this, through)
    }

    pub(super) fn question(&mut self, at: isize) -> isize {
        let before_colon = self.t.is(at + 1, Kind::Colon);
        if self.state.top_kind() == FrameKind::Params && before_colon {
            self.blanker.blank(self.t, at, at + 1);
        } else {
            self.state.top().ternaries += 1;
        }
        at + 1
    }

    pub(super) fn less_than(&mut self, at: isize) -> isize {
        let end = self.types.list(at);
        if end <= 0 {
            return at + 1;
        }
        let parameters = self.t.is(end, Kind::OpenParen);
        if self.state.header_pending || self.state.at_class_header() || parameters {
            return self.blanker.blank_through(self.t, at, end);
        }
        at + 1
    }

    /// `as` renames a component prop, is a cast after a value, and renames in specifiers.
    pub(super) fn as_cast(&mut self, at: isize) -> isize {
        let kind = self.state.top_kind();
        let component = self.state.top().component;
        let previous = self.blanker.previous(at);
        if previous < 0 || kind == FrameKind::Specifiers {
            return at + 1;
        }
        if kind == FrameKind::Params && component {
            self.blanker.blank(self.t, previous, at + 1);
            return at + 1;
        }
        let end = if self.t.is(previous, Kind::Multiply) {
            -1
        } else {
            self.types.of(at + 1, false)
        };
        if end <= 0 {
            return at + 1;
        }
        self.parenthesize(previous, at);
        self.blanker.blank_through(self.t, at, end)
    }

    /// Keeps a cast visible as a non-name expression, like the parentheses of `(x: T)`: a name or
    /// member path before `as` gets a `(` and `)` in the blanks around it, when both exist.
    /// Without them `x = x as T` would read as a self-assignment.
    fn parenthesize(&mut self, last: isize, as_at: isize) {
        if !self.t.is(last, Kind::Identifier) {
            return;
        }
        let mut first = last;
        while self.t.is(first - 1, Kind::Dot) && self.t.word(first - 2) {
            first -= 2;
        }
        let open = self.t.at(first).start.checked_sub(1);
        let close = self.t.at(last).stop;
        if close < self.t.at(as_at).start
            && self.blanker.is_blank(open)
            && self.blanker.is_blank(Some(close))
            && let Some(open) = open
        {
            self.blanker.overwrite(open, "(");
            self.blanker.overwrite(close, ")");
        }
    }

    /// A `+` or `-` before a class property name is its variance.
    pub(super) fn variance(&mut self, at: isize) -> isize {
        let frame = *self.state.top();
        if frame.kind == FrameKind::Class
            && frame.ternaries == 0
            && self.t.word(at + 1)
            && self.t.is(at + 2, Kind::Colon)
        {
            self.blanker.blank(self.t, at, at + 1);
        }
        at + 1
    }

    pub(super) fn separator(&mut self, at: isize) -> isize {
        if self.state.in_declaration_list() {
            if self.t.is(at, Kind::Comma) {
                self.state.expect_binding = true;
            } else {
                self.state.declaring = false;
            }
        }
        at + 1
    }

    fn annotation(&mut self, colon: isize) -> isize {
        let end = self.types.of(colon + 1, false);
        if end > 0 {
            self.blanker.blank_through(self.t, colon, end)
        } else {
            colon + 1
        }
    }
}
