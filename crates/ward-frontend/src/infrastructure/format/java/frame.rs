//! One bracket scope of the layout: the documents written inside it and the text that closes it,
//! the continuation lines of the statement being written in it, and the stack of open scopes.

use super::breaks;
use ward_analysis_engine::domain::format::Document;

/// The kinds of scope a frame can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// The whole file.
    Root,
    /// A block, a class body or a switch body, indented one level.
    Block,
    /// The statements under one switch label, indented one level.
    Case,
    /// An argument, parameter or array-initializer list, broken one item per line.
    Group,
    /// Any other parentheses or brackets, which never break on their own.
    Raw,
}

/// `body` indented by a number of levels.
pub(super) fn indented(body: Document, levels: usize) -> Document {
    (0..levels).fold(body, |wrapped, _| Document::indent(wrapped))
}

/// One open continuation: the index of the first part it holds and the kind of the token that
/// started it.
struct Continuation {
    start: usize,
    kind: u8,
}

pub(super) struct Frame {
    kind: Kind,
    close: &'static str,
    parts: Vec<Document>,
    open: Vec<Continuation>,
    levels: usize,
    text_block: bool,
}

// Creating a frame and describing it.
impl Frame {
    pub(super) fn new(kind: Kind, close: &'static str) -> Self {
        Self {
            kind,
            close,
            parts: Vec::new(),
            open: Vec::new(),
            levels: 0,
            text_block: false,
        }
    }

    /// Records that a text block is written in this scope.
    pub(super) fn note_text_block(&mut self) {
        self.text_block = true;
    }

    pub(super) fn kind(&self) -> Kind {
        self.kind
    }

    pub(super) fn has_close(&self, text: &str) -> bool {
        self.close == text
    }

    pub(super) fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// A list with nothing written in it yet.
    pub(super) fn starts_list(&self) -> bool {
        self.kind == Kind::Group && self.parts.is_empty()
    }

    pub(super) fn add(&mut self, document: Document) {
        self.parts.push(document);
    }
}

// Continuation lines.
impl Frame {
    /// Whether the statement has broken onto a continuation line.
    pub(super) fn continuation_active(&self) -> bool {
        !self.open.is_empty()
    }

    /// Breaks the line inside a statement. The first line break starts a continuation; a line
    /// that starts with a tighter kind of token goes one continuation deeper, and a looser one
    /// returns to the continuation of its kind.
    pub(super) fn continue_line(&mut self, levels: usize, line_kind: u8) {
        while self.open.len() > 1 && self.open.last().is_some_and(|c| c.kind > line_kind) {
            self.close_last();
        }
        if self.open.last().is_none_or(|c| line_kind > c.kind) {
            self.open.push(Continuation {
                start: self.parts.len(),
                kind: line_kind,
            });
        }
        self.levels = levels;
        self.parts.push(Document::hard_line());
    }

    /// Ends the open continuations: what each one holds moves to its continuation indentation.
    pub(super) fn end_continuations(&mut self) {
        while !self.open.is_empty() {
            self.close_last();
        }
    }
}

// Closing a frame.
impl Frame {
    fn close_last(&mut self) {
        let Some(last) = self.open.pop() else { return };
        let start = last.start.min(self.parts.len());
        let tail: Vec<Document> = self.parts.drain(start..).collect();
        self.parts
            .push(indented(Document::Concat(tail), self.levels));
    }

    pub(super) fn body(&mut self) -> Document {
        self.end_continuations();
        Document::Concat(std::mem::take(&mut self.parts))
    }

    /// Closes a block: its documents go one level deeper, then the close text follows a break.
    pub(super) fn close_block(mut self, parent: &mut Frame, close: &str) {
        self.end_continuations();
        if !self.parts.is_empty() {
            parent.add(Document::indent(self.body()));
            parent.add(Document::hard_line());
        }
        parent.add(Document::text(close));
    }

    /// Closes a group: its items break together, indented by the continuation levels.
    pub(super) fn close_group(mut self, parent: &mut Frame, close: &str, hard: bool, levels: usize) {
        self.end_continuations();
        if !self.parts.is_empty() {
            let first = if self.text_block { Document::hard_line() } else { Document::soft_line() };
            let mut items = vec![first];
            items.append(&mut self.parts);
            let closing = if hard { Document::hard_line() } else { Document::soft_line() };
            let inner = indented(Document::Concat(items), levels);
            parent.add(Document::group(Document::Concat(vec![inner, closing])));
        }
        parent.add(Document::text(close));
    }

    /// Closes a raw scope: its documents join the parent, and a forced break precedes the close.
    pub(super) fn close_raw(mut self, parent: &mut Frame, close: &str, hard: bool) {
        self.end_continuations();
        parent.parts.append(&mut self.parts);
        if hard {
            parent.add(Document::hard_line());
        }
        parent.add(Document::text(close));
    }
}

/// The open bracket scopes of one layout, innermost last, with the switch-label handling.
pub(super) struct Stack {
    frames: Vec<Frame>,
}

// Reading and changing the stack of frames.
impl Stack {
    pub(super) fn new() -> Self {
        Self {
            frames: vec![Frame::new(Kind::Root, "")],
        }
    }

    /// The innermost scope; the root is never popped while a source balances.
    pub(super) fn current(&mut self) -> &mut Frame {
        let last = self.frames.len() - 1;
        &mut self.frames[last]
    }

    pub(super) fn current_ref(&self) -> &Frame {
        &self.frames[self.frames.len() - 1]
    }

    pub(super) fn block_top(&self) -> bool {
        breaks::is_block_like(self.current_ref().kind())
    }

    pub(super) fn is_root_only(&self) -> bool {
        self.frames.len() == 1
    }

    pub(super) fn push(&mut self, kind: Kind, close: &'static str) {
        self.frames.push(Frame::new(kind, close));
    }

    /// Pops the innermost scope, or none when only the root is left.
    pub(super) fn pop(&mut self) -> Option<Frame> {
        if self.frames.len() > 1 { self.frames.pop() } else { None }
    }
}

// Case labels and the root frame.
impl Stack {
    /// Ends the statements of the previous switch label when a new label starts.
    pub(super) fn end_case_labels(&mut self, text: &str) {
        if breaks::is_case_label(text) {
            self.end_cases();
        }
    }

    /// Ends every open switch-label scope, so the next closing bracket finds its own scope.
    pub(super) fn end_cases(&mut self) {
        while self.current_ref().kind() == Kind::Case {
            self.pop_case();
        }
    }

    /// Pops a switch-label scope and writes its statements, indented, into the enclosing block.
    pub(super) fn pop_case(&mut self) {
        let Some(mut frame) = self.pop() else { return };
        if !frame.is_empty() {
            self.current().add(Document::indent(frame.body()));
        }
    }

    /// The root document at the end of the layout.
    pub(super) fn into_root(mut self) -> Document {
        self.frames[0].body()
    }

    pub(super) fn root_add(&mut self, document: Document) {
        self.frames[0].add(document);
    }
}
