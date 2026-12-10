//! Opens and closes the brackets of the token scan, as `FlowBrackets` does: tells a parameter
//! list, a call, a cast, a class body and an object apart, and blanks what follows a parameter
//! list.

use super::kind::Kind;
use super::state::{Frame, FrameKind};
use super::stripper::Stripper;

const ROOT_DEPTH: usize = 1;

/// Token types after which a `(` or `<` continues an expression.
const OPERANDS: &[Kind] = &[
    Kind::Identifier,
    Kind::CloseParen,
    Kind::CloseBracket,
    Kind::This,
    Kind::Super,
    Kind::MoreThan,
    Kind::As,
    Kind::From,
    Kind::Of,
    Kind::StringLiteral,
    Kind::DecimalLiteral,
    Kind::NullLiteral,
    Kind::BooleanLiteral,
    Kind::BackTick,
];

impl Stripper<'_> {
    pub(super) fn open(&mut self, at: isize) -> isize {
        let kind = self.t.kind(at);
        let frame = match kind {
            Kind::OpenParen => self.paren_frame(at),
            Kind::OpenBrace => self.brace_frame(at),
            _ => Frame::of(FrameKind::Other),
        };
        let pattern = matches!(kind, Kind::OpenBrace | Kind::OpenBracket);
        if pattern && self.state.at_binding() {
            let after = self.t.partner(at) + 1;
            self.state.binding_read(after);
        }
        self.state.push(frame);
        at + 1
    }

    pub(super) fn close(&mut self, at: isize) -> isize {
        if self.state.depth() <= ROOT_DEPTH {
            return at + 1;
        }
        let Some(frame) = self.state.pop() else {
            return at + 1;
        };
        if self.state.declaring && self.state.depth() < self.state.decl_depth {
            self.state.declaring = false;
        }
        if frame.kind == FrameKind::Params {
            self.after_parameters(at, frame)
        } else {
            at + 1
        }
    }

    fn brace_frame(&mut self, at: isize) -> Frame {
        if self.opens_specifiers(self.blanker.previous(at)) {
            return Frame::of(FrameKind::Specifiers);
        }
        if self.state.at_class_header() {
            self.state.class_pending = false;
            return Frame::of(FrameKind::Class);
        }
        Frame::of(FrameKind::Brace)
    }

    /// The braces of `import {a as b}` and `export {a as b}`, where `as` renames.
    fn opens_specifiers(&self, previous: isize) -> bool {
        self.t.is(previous, Kind::Import)
            || self.t.is(previous, Kind::Export)
            || self.t.is(previous, Kind::Comma) && self.t.is(previous - 2, Kind::Import)
    }

    fn paren_frame(&mut self, at: isize) -> Frame {
        let previous = self.blanker.previous(at);
        if self.state.header_pending {
            let component = self.state.component_pending;
            self.state.header_pending = false;
            self.state.component_pending = false;
            return Frame::new(FrameKind::Params, false, component);
        }
        if self.is_method(at, previous) {
            return Frame::of(FrameKind::Params);
        }
        if !self.is_operand(previous) && self.is_arrow(at) {
            return Frame::new(FrameKind::Params, true, false);
        }
        let call = self.is_operand(previous) || self.t.is(previous, Kind::QuestionMarkDot);
        Frame::of(if call {
            FrameKind::Call
        } else {
            FrameKind::Paren
        })
    }

    fn is_operand(&self, index: isize) -> bool {
        index >= 0 && OPERANDS.contains(&self.t.kind(index))
    }

    /// A method head in a class or object: `name(...) {}`, `[key](...): T {}`.
    fn is_method(&self, at: isize, previous: isize) -> bool {
        let kind = self.state.top_kind();
        let named =
            self.t.is(previous, Kind::Identifier) || self.t.is(previous, Kind::CloseBracket);
        if previous < 0 || !named || kind != FrameKind::Class && kind != FrameKind::Brace {
            return false;
        }
        let after = self.t.partner(at) + 1;
        if self.t.is(after, Kind::OpenBrace) {
            return true;
        }
        if !self.t.is(after, Kind::Colon) {
            return false;
        }
        let end = self.types.return_type(after + 1, false);
        end > 0 && self.t.is(end, Kind::OpenBrace)
    }

    /// Tells whether the parentheses at `at` are arrow parameters, with or without a type.
    fn is_arrow(&self, at: isize) -> bool {
        let close = self.t.partner(at);
        if close < at {
            return false;
        }
        if self.t.is(close + 1, Kind::Arrow) {
            return true;
        }
        if !self.t.is(close + 1, Kind::Colon) {
            return false;
        }
        let end = self.types.return_type(close + 2, true);
        end > 0 && self.t.is(end, Kind::Arrow)
    }

    /// Blanks the return type, the predicate and the `renders` clause after parameters.
    fn after_parameters(&mut self, close: isize, frame: Frame) -> isize {
        let next = close + 1;
        if self.t.is(next, Kind::Colon) {
            let end = self.types.return_type(next + 1, frame.arrow);
            return if end > 0 {
                self.blanker.blank_through(self.t, next, end)
            } else {
                next
            };
        }
        if frame.component && self.t.is_text(next, "renders") {
            let end = self.types.of(self.types.after_render_marker(next), false);
            return if end > 0 {
                self.blanker.blank_through(self.t, next, end)
            } else {
                next
            };
        }
        next
    }
}
