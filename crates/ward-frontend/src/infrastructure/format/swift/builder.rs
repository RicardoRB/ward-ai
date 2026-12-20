//! Builds the layout document of one Swift file from its significant tokens, as `SwiftDocBuilder`,
//! `SwiftBrackets` and `SwiftFrame` do. Line breaks come from the source; the only breaks the
//! formatter adds are inside a bracket list on one source line that has a top-level comma.

use super::gaps;
use super::source::{Source, count_newlines};
use ward_analysis_engine::domain::format::Document;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Root,
    Plain,
    Block,
    Switch,
    CaseBody,
    Indent,
    Group,
}

struct Frame {
    kind: Kind,
    close: Option<usize>,
    open_text: String,
    close_text: String,
    parts: Vec<Document>,
    switch_pending: bool,
    label_open: bool,
}

impl Frame {
    fn of(kind: Kind, close: Option<usize>) -> Self {
        Self {
            kind,
            close,
            open_text: String::new(),
            close_text: String::new(),
            parts: Vec::new(),
            switch_pending: false,
            label_open: false,
        }
    }

    fn document(self) -> Document {
        let body = Document::concat(self.parts);
        match self.kind {
            Kind::Group => Document::group(Document::concat(vec![
                Document::text(self.open_text),
                Document::indent(body),
                Document::soft_line(),
                Document::text(self.close_text),
            ])),
            Kind::Switch => body,
            _ => Document::indent(body),
        }
    }
}

pub(super) struct Builder<'s> {
    src: &'s Source,
    max_blank_lines: usize,
    closes: Vec<Option<usize>>,
    stack: Vec<Frame>,
}

fn is_opener(text: &str) -> bool {
    matches!(text, "(" | "[" | "{")
}

fn is_closer(text: &str) -> bool {
    matches!(text, ")" | "]" | "}")
}

// Building and stepping.
impl<'s> Builder<'s> {
    pub(super) fn new(src: &'s Source, max_blank_lines: usize) -> Self {
        let mut closes = vec![None; src.tokens.len()];
        let mut open = Vec::new();
        for (index, token) in src.tokens.iter().enumerate() {
            if is_opener(&token.text) {
                open.push(index);
            } else if is_closer(&token.text)
                && let Some(opened) = open.pop()
            {
                closes[opened] = Some(index);
            }
        }
        Self {
            src,
            max_blank_lines,
            closes,
            stack: Vec::new(),
        }
    }

    pub(super) fn build(mut self) -> Document {
        self.stack.push(Frame::of(Kind::Root, None));
        for index in 0..self.src.tokens.len() {
            self.step(index);
        }
        if let Some(last) = self.src.tokens.last() {
            let newlines = count_newlines(&self.src.after(last));
            if newlines > 0 {
                let gap = gaps::newlines(newlines, self.max_blank_lines);
                self.stack[0].parts.push(gap);
            }
        }
        // Frames still open at the end are dropped, as in 0.12.x; the safety checks refuse the
        // text that loses.
        Document::concat(std::mem::take(&mut self.stack[0].parts))
    }

    fn text(&self, index: usize) -> &str {
        &self.src.tokens[index].text
    }

    fn top(&mut self) -> &mut Frame {
        let last = self.stack.len() - 1;
        &mut self.stack[last]
    }

    fn top_kind(&self) -> Kind {
        self.stack.last().map_or(Kind::Root, |frame| frame.kind)
    }

    fn step(&mut self, index: usize) {
        let label = self.is_label(index);
        if self.close_before(index, label) {
            return;
        }
        if index > 0 {
            let gap = self.gap(index);
            self.top().parts.push(gap);
        }
        self.emit_opening(index);
        if self.text(index) == ":" && self.top_kind() == Kind::Switch {
            let open = std::mem::take(&mut self.top().label_open);
            if open {
                self.stack.push(Frame::of(Kind::CaseBody, None));
            }
        }
    }

    fn close_before(&mut self, index: usize, label: bool) -> bool {
        if self.text(index) == "}" {
            while self.top_kind() == Kind::CaseBody {
                self.pop_frame();
            }
        }
        if self.top_kind() == Kind::Group && self.top().close == Some(index) {
            self.pop_frame();
            return true;
        }
        if label {
            if self.top_kind() == Kind::CaseBody {
                self.pop_frame();
            }
            self.top().label_open = true;
        }
        if self.top().close == Some(index) {
            self.pop_frame();
        }
        false
    }
}

// Frames and spacing.
impl<'s> Builder<'s> {
    fn emit_opening(&mut self, index: usize) {
        let opened = self.open_kind(index);
        let close = self.closes[index];
        let text = self.text(index).to_owned();
        if opened == Kind::Group {
            let mut frame = Frame::of(Kind::Group, close);
            frame.close_text = close.map(|c| self.text(c).to_owned()).unwrap_or_default();
            frame.open_text = text;
            self.stack.push(frame);
            return;
        }
        self.top().parts.push(Document::text(text.replace("\r\n", "\n")));
        if matches!(opened, Kind::Block | Kind::Switch | Kind::Indent) {
            self.stack.push(Frame::of(opened, close));
        }
        if text == "switch" {
            self.top().switch_pending = true;
        }
    }

    fn open_kind(&mut self, index: usize) -> Kind {
        let text = self.text(index).to_owned();
        if text == "{" {
            let pending = std::mem::take(&mut self.top().switch_pending);
            return if pending { Kind::Switch } else { Kind::Block };
        }
        if text != "(" && text != "[" {
            return Kind::Plain;
        }
        let Some(close) = self.closes[index] else {
            return Kind::Plain;
        };
        if self.spans_lines(index, close) {
            return if self.opens_spanning_later(index) {
                Kind::Plain
            } else {
                Kind::Indent
            };
        }
        if self.has_top_level_comma(index, close) {
            Kind::Group
        } else {
            Kind::Plain
        }
    }

    fn spans_lines(&self, index: usize, close: usize) -> bool {
        self.src.tokens[index].line != self.src.tokens[close].line
    }

    fn opens_spanning_later(&self, index: usize) -> bool {
        let line = self.src.tokens[index].line;
        for later in index + 1..self.src.tokens.len() {
            if self.src.tokens[later].line != line {
                return false;
            }
            let opener = matches!(self.text(later), "(" | "[");
            if opener && self.closes[later].is_some_and(|close| self.spans_lines(later, close)) {
                return true;
            }
        }
        false
    }

    fn has_top_level_comma(&self, index: usize, close: usize) -> bool {
        let mut depth = 0_i32;
        for inner in index + 1..close {
            let text = self.text(inner);
            if is_opener(text) {
                depth += 1;
            } else if is_closer(text) {
                depth -= 1;
            } else if depth == 0 && text == "," {
                return true;
            }
        }
        false
    }

    fn pop_frame(&mut self) {
        if let Some(frame) = self.stack.pop() {
            self.top().parts.push(frame.document());
        }
    }

    fn gap(&mut self, index: usize) -> Document {
        let tokens = &self.src.tokens;
        let before = index.checked_sub(2).map(|i| &tokens[i]);
        let previous = &tokens[index - 1];
        let token = &tokens[index];
        let between = self.src.between(previous, token);
        let newlines = count_newlines(&between);
        if newlines > 0 {
            return gaps::newlines(newlines, self.max_blank_lines);
        }
        let frame = &self.stack[self.stack.len() - 1];
        if frame.kind == Kind::Group {
            let first = frame.parts.is_empty();
            return gaps::group_gap(self.src, (before, previous, token), &between, first);
        }
        gaps::space(self.src, (before, previous, token), &between)
    }

    fn is_label(&self, index: usize) -> bool {
        let text = self.text(index);
        if text != "case" && text != "default" {
            return false;
        }
        if !matches!(self.top_kind(), Kind::Switch | Kind::CaseBody) {
            return false;
        }
        if index == 0 {
            return true;
        }
        let previous = &self.src.tokens[index - 1];
        if previous.text == "." {
            return false;
        }
        let between = self.src.between(previous, &self.src.tokens[index]);
        matches!(previous.text.as_str(), "{" | "}" | ";" | ":") || count_newlines(&between) > 0
    }
}
