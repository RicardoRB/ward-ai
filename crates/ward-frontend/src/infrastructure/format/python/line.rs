//! Builds the layout of one logical line: its tokens, the comments inside it and the line breaks
//! the source has at backslashes. Breaks inside brackets are allowed only after an opening
//! bracket, after a comma and before a closing bracket, so the printer breaks a long line there.

use super::chunk::{Chunk, Code};
use super::entries::Entry;
use super::frame::Frame;
use super::spacing;
use ward_analysis_engine::domain::format::Document;

const COMMENT_GAP: &str = "  ";
const CONTINUATION: &str = " \\";
const BACKSLASH: u16 = b'\\' as u16;
const COLON: &str = ":";
const COMMA: &str = ",";

/// The separator before a token: what the printer does at that point.
#[derive(Clone, Copy)]
enum Sep {
    None,
    Space,
    Line,
    Soft,
    Hard,
    Backslash,
}

impl Sep {
    fn doc(self) -> Document {
        match self {
            Self::None => Document::text(""),
            Self::Space => Document::text(" "),
            Self::Line => Document::line(),
            Self::Soft => Document::soft_line(),
            Self::Hard => Document::hard_line(),
            Self::Backslash => Document::concat(vec![
                Document::text(CONTINUATION),
                Document::indent(Document::hard_line()),
            ]),
        }
    }
}

/// One logical line under construction.
pub(super) struct Line<'a> {
    units: &'a [u16],
    depth: usize,
    indent_unit: &'a str,
    frames: Vec<Frame>,
    tokens: Vec<Entry>,
    need_break: bool,
}

// Adding to a line.
impl<'a> Line<'a> {
    /// Starts a logical line: `units` is the whole source, for the characters between tokens.
    pub(super) fn new(units: &'a [u16], depth: usize, indent_unit: &'a str) -> Self {
        Self {
            units,
            depth,
            indent_unit,
            frames: vec![Frame::root()],
            tokens: Vec::new(),
            need_break: false,
        }
    }

    /// Adds a comment inside the line. A comment ends its physical line, so the next token starts a
    /// new one.
    pub(super) fn add_comment(&mut self, comment: &Entry) {
        let item = if comment.own_line {
            Document::concat(vec![Document::hard_line(), Document::text(&comment.text)])
        } else {
            Document::text(format!("{COMMENT_GAP}{}", comment.text))
        };
        self.top().items.push(item);
        self.need_break = true;
    }

    /// Whether a bracket is open, so that a comment here stays inside the line.
    pub(super) fn inside_brackets(&self) -> bool {
        self.frames.len() > 1
    }

    /// Adds a token of the line.
    pub(super) fn add_token(&mut self, token: &Entry) {
        let backslash = self.continues_from_previous(token);
        if spacing::is_closer(&token.text) && self.frames.len() > 1 {
            self.close_frame(token, backslash);
        } else if spacing::is_opener(&token.text) {
            self.open_frame(token, backslash);
        } else {
            let separator = self.separator(token, backslash).doc();
            let frame = self.top();
            frame.items.push(separator);
            frame.items.push(Document::text(&token.text));
            frame.mark(&token.text);
        }
        self.need_break = false;
        self.tokens.push(token.clone());
    }

    /// Closes the line and builds its chunk, indentation included.
    pub(super) fn into_chunk(mut self) -> Chunk {
        while self.frames.len() > 1 {
            let inner = self.frames.pop().unwrap_or_else(Frame::root);
            let outer = self.top();
            outer.items.push(Document::text(inner.opener()));
            outer.items.extend(inner.items);
        }
        let root = self.frames.pop().unwrap_or_else(Frame::root);
        let mut body = Document::concat(root.items);
        for _ in 0..self.depth {
            body = Document::indent(body);
        }
        let indented = Document::concat(vec![
            Document::text(self.indent_unit.repeat(self.depth)),
            body,
        ]);
        Chunk::Code(Code {
            depth: self.depth,
            first: self.tokens.first().map(|t| t.text.clone()).unwrap_or_default(),
            second: self.tokens.get(1).map(|t| t.text.clone()).unwrap_or_default(),
            opens_block: self.tokens.last().is_some_and(|t| t.text == COLON),
            doc: indented,
        })
    }

    fn top(&mut self) -> &mut Frame {
        let last = self.frames.len() - 1;
        &mut self.frames[last]
    }
}

// Brackets, separators and continuation.
impl<'a> Line<'a> {
    fn open_frame(&mut self, token: &Entry, backslash: bool) {
        let separator = self.separator(token, backslash).doc();
        let before_previous = self.tokens.len().checked_sub(2).and_then(|i| self.tokens.get(i));
        let subscript = spacing::is_subscript(&token.text, self.tokens.last())
            && !spacing::is_type_parameters(before_previous);
        self.top().items.push(separator);
        self.frames.push(Frame::bracket(&token.text, subscript));
    }

    fn close_frame(&mut self, closer: &Entry, backslash: bool) {
        let frame = self.frames.pop().unwrap_or_else(Frame::root);
        let opened = Document::text(frame.opener());
        let closed = Document::text(&closer.text);
        let group = if frame.items.is_empty() && !backslash {
            Document::concat(vec![opened, closed])
        } else {
            let closing = self.closing(backslash);
            Document::group(Document::concat(vec![
                opened,
                Document::indent(Document::concat(frame.items)),
                closing,
                closed,
            ]))
        };
        self.top().items.push(group);
    }

    /// The break before a closing bracket. A trailing comma keeps the bracket broken, as the
    /// source had it.
    fn closing(&self, backslash: bool) -> Document {
        if self.need_break || self.tokens.last().is_some_and(|prev| prev.text == COMMA) {
            return Document::hard_line();
        }
        if backslash {
            return Document::concat(vec![Document::text(CONTINUATION), Document::hard_line()]);
        }
        Document::soft_line()
    }

    fn separator(&self, next: &Entry, backslash: bool) -> Sep {
        if self.need_break {
            return Sep::Hard;
        }
        if backslash {
            return Sep::Backslash;
        }
        let Some(prev) = self.tokens.last() else {
            return Sep::None;
        };
        let frame = &self.frames[self.frames.len() - 1];
        if !frame.is_root() && frame.items.is_empty() {
            return Sep::Soft;
        }
        if !frame.is_root() && prev.text == COMMA {
            return Sep::Line;
        }
        let before_previous = self.tokens.len().checked_sub(2).and_then(|i| self.tokens.get(i));
        if spacing::space(before_previous, prev, next, frame) {
            Sep::Space
        } else {
            Sep::None
        }
    }

    /// Whether the source has a backslash between the previous token and this one; the window is
    /// read in UTF-16 units, as the Java formatter did.
    fn continues_from_previous(&self, token: &Entry) -> bool {
        let Some(prev) = self.tokens.last() else {
            return false;
        };
        let from = usize::try_from(prev.stop + 1).unwrap_or(0);
        let to = usize::try_from(token.start).unwrap_or(0);
        self.units
            .get(from..to)
            .is_some_and(|window| window.contains(&BACKSLASH))
    }
}
