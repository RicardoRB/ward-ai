//! Turns the leaves of the shaped tree into layout tokens. A template literal, from its opening
//! backtick to its closing one, and a JSX element, from its `<` to the end that matches it, each
//! become one token whose text is their exact source, so no space inside them moves.

use super::parse::{Leaf, SourceText};
use super::token::{EcmaToken, Kind};

const BACKTICK: &str = "`";
const OPEN_BRACE: &str = "{";
const CLOSE_BRACE: &str = "}";
const TEMPLATE_EXPRESSION: &str = "${";
/// One character of the text of a template literal, which may be a brace that opens nothing.
const TEMPLATE_CHARACTER: &str = "TemplateStringAtom";
const LINE_COMMENT_START: &str = "//";
/// The token that opens a JSX element.
const JSX_OPEN: &str = "JsxOpenLt";
/// The tokens that end a JSX element: `/>` and the `>` of a closing tag.
const JSX_ENDS: [&str; 2] = ["'/>'", "JsxClosingTagEnd"];

/// What an open bracket of a template literal stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Template,
    Expression,
    Brace,
}

/// Where a token that spans several leaves started.
#[derive(Debug, Clone, Copy)]
struct Start {
    offset: usize,
    line: usize,
    space: bool,
}

/// Collects the layout tokens of one source, one leaf or run of whitespace at a time.
pub(super) struct Collector<'a> {
    source: &'a SourceText<'a>,
    tokens: Vec<EcmaToken>,
    modes: Vec<Mode>,
    template_depth: usize,
    template: Start,
    pending_space: bool,
    jsx_depth: usize,
    jsx: Start,
}

impl<'a> Collector<'a> {
    /// A collector that slices template literals and JSX elements from `source`.
    pub(super) const fn new(source: &'a SourceText<'a>) -> Self {
        Self {
            source,
            tokens: Vec::new(),
            modes: Vec::new(),
            template_depth: 0,
            template: Start {
                offset: 0,
                line: 0,
                space: false,
            },
            pending_space: false,
            jsx_depth: 0,
            jsx: Start {
                offset: 0,
                line: 0,
                space: false,
            },
        }
    }

    /// Notes whitespace before the next leaf; inside a template or JSX it is part of their text.
    pub(super) fn whitespace(&mut self) {
        if self.jsx_depth == 0 && self.template_depth == 0 {
            self.pending_space = true;
        }
    }

    /// Adds one leaf, a code token or a comment, in order.
    pub(super) fn leaf(&mut self, leaf: &Leaf) {
        if self.jsx_depth > 0 || (self.template_depth == 0 && leaf.kind == JSX_OPEN) {
            self.accept_jsx(leaf);
        } else if self.template_depth > 0 || (!leaf.comment && leaf.text == BACKTICK) {
            self.accept_template(leaf);
        } else {
            self.tokens.push(EcmaToken {
                text: leaf.text.clone(),
                line: leaf.line,
                kind: kind(leaf),
                space_before: self.pending_space,
            });
            self.pending_space = false;
        }
    }

    /// The layout tokens collected.
    pub(super) fn finish(self) -> Vec<EcmaToken> {
        self.tokens
    }

    fn begin(&mut self, leaf: &Leaf) -> Start {
        let start = Start {
            offset: leaf.start,
            line: leaf.line,
            space: self.pending_space,
        };
        self.pending_space = false;
        start
    }

    fn push_span(&mut self, start: Start, end: usize) {
        self.tokens.push(EcmaToken {
            text: self.source.slice(start.offset, end).to_owned(),
            line: start.line,
            kind: Kind::Code,
            space_before: start.space,
        });
    }

    fn accept_jsx(&mut self, leaf: &Leaf) {
        if self.jsx_depth == 0 {
            self.jsx = self.begin(leaf);
        }
        if leaf.kind == JSX_OPEN {
            self.jsx_depth += 1;
        } else if JSX_ENDS.contains(&leaf.kind.as_str()) {
            self.jsx_depth = self.jsx_depth.saturating_sub(1);
        }
        if self.jsx_depth == 0 {
            self.push_span(self.jsx, leaf.end);
        }
    }

    fn accept_template(&mut self, leaf: &Leaf) {
        if self.template_depth == 0 {
            self.template = self.begin(leaf);
        }
        if leaf.kind != TEMPLATE_CHARACTER {
            self.update_modes(&leaf.text);
        }
        if self.template_depth == 0 {
            self.push_span(self.template, leaf.end);
        }
    }

    fn update_modes(&mut self, text: &str) {
        match text {
            BACKTICK => self.toggle_template(),
            TEMPLATE_EXPRESSION => self.modes.push(Mode::Expression),
            OPEN_BRACE => self.modes.push(Mode::Brace),
            CLOSE_BRACE => {
                self.modes.pop();
            }
            _ => {}
        }
    }

    fn toggle_template(&mut self) {
        if self.modes.last() == Some(&Mode::Template) {
            self.modes.pop();
            self.template_depth -= 1;
        } else {
            self.modes.push(Mode::Template);
            self.template_depth += 1;
        }
    }
}

fn kind(leaf: &Leaf) -> Kind {
    if !leaf.comment {
        Kind::Code
    } else if leaf.text.starts_with(LINE_COMMENT_START) {
        Kind::LineComment
    } else {
        Kind::BlockComment
    }
}
