//! Builds the layout document of one Rust file from its tokens. Line breaks come from the source:
//! a break stays a break and a run of blank lines collapses to the maximum. Brackets that span
//! lines indent their lines by one level; a statement that continues on a new line, such as a
//! method chain, is indented one more level until the statement ends; a `where` clause indents
//! its bounds until the body.

use super::boundaries::{Boundaries, FrameKind};
use super::kinds::Kind;
use super::parse::Token;
use super::spacing::Spacing;
use ward_analysis_engine::domain::format::Document;

/// What started a continuation: it decides whether a later break indents once more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// A `where` clause: it lasts until the item's body.
    Where,
    /// The line after `=` or `=>`.
    Assignment,
    /// A line that starts with a method call or field access.
    Dot,
    /// Any other line of a continued statement, or a bracket.
    Other,
}

/// One level of nesting while the document is built: its parts and how it indents them.
struct Frame {
    kind: FrameKind,
    close: Option<usize>,
    origin: Origin,
    parts: Vec<Document>,
}

impl Frame {
    const fn new(kind: FrameKind, close: Option<usize>, origin: Origin) -> Self {
        Self {
            kind,
            close,
            origin,
            parts: Vec::new(),
        }
    }

    fn document(self) -> Document {
        let body = Document::concat(self.parts);
        if matches!(self.kind, FrameKind::Plain | FrameKind::Root) {
            body
        } else {
            Document::indent(body)
        }
    }
}

/// The stack of nesting levels of the document being built.
struct Frames {
    stack: Vec<Frame>,
}

impl Frames {
    fn top(&mut self) -> &mut Frame {
        self.stack.last_mut().expect("the root frame stays")
    }

    fn top_is(&self, kind: FrameKind, origin: impl Fn(Origin) -> bool) -> bool {
        self.stack
            .last()
            .is_some_and(|f| f.kind == kind && origin(f.origin))
    }

    /// Closes the innermost frame and adds its document to the frame around it.
    fn pop(&mut self) {
        if self.stack.len() > 1
            && let Some(frame) = self.stack.pop()
        {
            self.top().parts.push(frame.document());
        }
    }

    /// Closes the continuation frames on top, the one of a `where` clause too if asked.
    fn pop_continuations(&mut self, including_where: bool) {
        while self.top_is(FrameKind::Continuation, |o| including_where || o != Origin::Where) {
            self.pop();
        }
    }

    /// Closes the continuation of a `where` clause when the body begins.
    fn pop_where(&mut self) {
        while self.top_is(FrameKind::Continuation, |o| o == Origin::Where) {
            self.pop();
        }
    }

    /// Indents a line that continues the statement: once for the statement, and once more for a
    /// method chain after an assignment or a line that starts a binary operand.
    fn continue_statement(&mut self, origin: Origin, dot: bool) {
        let top = self.top();
        match top.kind {
            FrameKind::Hugging => {}
            FrameKind::Continuation => {
                if top.origin == Origin::Assignment || dot && top.origin == Origin::Other {
                    let next = if dot { Origin::Dot } else { Origin::Other };
                    self.stack.push(Frame::new(FrameKind::Continuation, None, next));
                }
            }
            _ => self.stack.push(Frame::new(FrameKind::Continuation, None, origin)),
        }
    }

    fn finish(mut self) -> Document {
        while self.stack.len() > 1 {
            self.pop();
        }
        self.stack.pop().map_or_else(|| Document::concat(Vec::new()), Frame::document)
    }
}

pub(super) struct Builder<'a> {
    source: &'a str,
    tokens: &'a [Token],
    kinds: &'a [Kind],
    boundaries: Boundaries<'a>,
    spacing: Spacing<'a>,
    frames: Frames,
    where_open: bool,
    flat_chain: bool,
}

impl<'a> Builder<'a> {
    pub(super) fn new(
        source: &'a str,
        tokens: &'a [Token],
        kinds: &'a [Kind],
        spacing: Spacing<'a>,
    ) -> Self {
        Self {
            source,
            tokens,
            kinds,
            boundaries: Boundaries::new(tokens, kinds),
            spacing,
            frames: Frames {
                stack: vec![Frame::new(FrameKind::Root, None, Origin::Other)],
            },
            where_open: false,
            flat_chain: false,
        }
    }

    /// The document of the whole source, to be printed by the document printer.
    pub(super) fn build(mut self, max_blank_lines: usize) -> Document {
        for index in 0..self.tokens.len() {
            self.step(index, max_blank_lines);
        }
        self.frames.finish()
    }

    fn step(&mut self, index: usize, max_blank_lines: usize) {
        let text = self.tokens[index].text.as_str();
        self.close_before(index);
        if index > 0 {
            // the gap may push or pop frames, so it is built before its frame is chosen
            let gap = self.gap(index, max_blank_lines);
            self.frames.top().parts.push(gap);
        }
        self.frames
            .top()
            .parts
            .push(Document::text(text.replace("\r\n", "\n")));
        if let Some(close) = self.boundaries.close_for(index) {
            let kind = self.boundaries.frame_kind(index);
            self.frames.stack.push(Frame::new(kind, Some(close), Origin::Other));
        }
        if text == "where" && self.kinds[index] == Kind::Keyword {
            self.where_open = true;
        } else if text == "{" || text == ";" {
            self.where_open = false;
        }
    }

    fn close_before(&mut self, index: usize) {
        if self.kinds[index] == Kind::LeftBrace {
            self.frames.pop_where();
        }
        if self.boundaries.is_closer(index) {
            self.frames.pop_continuations(true);
            if self.frames.top().close == Some(index) {
                self.frames.pop();
            }
        }
    }

    fn gap(&mut self, index: usize, max_blank_lines: usize) -> Document {
        let between = &self.source[self.tokens[index - 1].end..self.tokens[index].start];
        let newlines = between.matches('\n').count();
        if newlines == 0 {
            return Document::text(self.spacing.gap(index, between));
        }
        self.line_break(index);
        self.lines(newlines, index, max_blank_lines)
    }

    /// The line break and the blank lines to keep; blank lines go after an opening bracket and
    /// before a closing one.
    fn lines(&self, newlines: usize, index: usize, max_blank_lines: usize) -> Document {
        let tight = matches!(self.kinds[index - 1], Kind::Open | Kind::LeftBrace)
            || matches!(self.kinds[index], Kind::Close | Kind::RightBrace);
        let blank = (newlines - 1).min(if tight { 0 } else { max_blank_lines });
        let mut parts: Vec<Document> = (0..blank).map(|_| Document::text("\n")).collect();
        parts.push(Document::hard_line());
        Document::concat(parts)
    }

    /// Closes or opens the continuation frame for a line break before the token.
    fn line_break(&mut self, index: usize) {
        let before = self.boundaries.last_code(index.checked_sub(1));
        let after = self.boundaries.next_code(index);
        let dot = after.is_some_and(|a| self.kinds[a] == Kind::Dot);
        if self.keeps_indent(before, after, dot) {
            return;
        }
        if self.boundaries.is_boundary(before, after) {
            let to_body = after.is_some_and(|a| self.tokens[a].text == "{");
            let ended = before.is_some_and(|b| self.tokens[b].text == ";");
            self.frames.pop_continuations(to_body || ended);
        } else {
            let origin = self.origin_of(before, dot);
            self.frames.continue_statement(origin, dot);
        }
    }

    /// A line that closes a bracket, or a chain item that stays flat, changes no frame.
    fn keeps_indent(&mut self, before: Option<usize>, after: Option<usize>, dot: bool) -> bool {
        if after.is_some_and(|a| self.boundaries.is_closer(a)) {
            return true;
        }
        self.flat_chain =
            self.boundaries.joins_multiline(before, after) || self.flat_chain && dot;
        self.flat_chain
    }

    fn origin_of(&self, before: Option<usize>, dot: bool) -> Origin {
        if self.where_open {
            Origin::Where
        } else if self.boundaries.is_assignment(before) {
            Origin::Assignment
        } else if dot {
            Origin::Dot
        } else {
            Origin::Other
        }
    }
}
