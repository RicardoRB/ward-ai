//! Maps the tokens of one TypeScript or JavaScript source to a [`Document`]. It decides where a line
//! may break, and never changes a token. A statement keeps the line break the author wrote, and a
//! block or a semicolon always starts a new line. A bracket list without a block or a semicolon
//! becomes one group that breaks one item per line when it does not fit. Inside a group the
//! author's line breaks are ignored, except that an object keeps a break after its brace.

use super::brackets::Brackets;
use super::spacing::Spacing;
use super::text;
use super::token::{EcmaToken, Kind};
use ward_analysis_engine::domain::format::Document;

const COMMA: &str = ",";
const SEMICOLON: &str = ";";
const OPEN_BRACE: &str = "{";
const CLOSE_BRACE: &str = "}";
const BLOCK_FOLLOWERS: [&str; 3] = ["else", "catch", "finally"];
const NO_SPACE_BEFORE: [&str; 6] = [")", "]", ",", ";", ".", "?."];

/// Where a token sits: the top level or a block, a group, or a bracket list with a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Context {
    Top,
    Block,
    Group,
    Flat,
}

/// Builds the document of one source.
pub(super) struct DocBuilder<'a> {
    tokens: &'a [EcmaToken],
    max_blank_lines: usize,
    brackets: Brackets<'a>,
    spacing: Spacing<'a>,
}

// Building the document.
impl<'a> DocBuilder<'a> {
    /// Analyzes the tokens once.
    pub(super) fn new(tokens: &'a [EcmaToken], max_blank_lines: usize) -> Self {
        Self {
            tokens,
            max_blank_lines,
            brackets: Brackets::new(tokens),
            spacing: Spacing::new(tokens),
        }
    }

    /// The document for the whole source, ending with a line break.
    pub(super) fn build(&self) -> Document {
        if self.tokens.is_empty() {
            return Document::text("");
        }
        Document::concat(vec![
            self.items(0, self.tokens.len(), Context::Top),
            Document::hard_line(),
        ])
    }

    /// The items from `from` up to `to`, each with the separator before it.
    fn items(&self, from: usize, to: usize, context: Context) -> Document {
        let mut parts = Vec::new();
        let mut index = from;
        while index < to {
            if index > 0 {
                parts.push(self.separator(index - 1, index, context));
            }
            if let Some(close) = self.brackets.closer_of(index).filter(|&close| close < to) {
                parts.push(self.container(index, close));
                index = close + 1;
            } else if context == Context::Group && self.ends_group_with_comma(index, to) {
                // A comma that ends a grouped list is kept only when the list breaks.
                parts.push(Document::if_break(
                    Document::text(COMMA),
                    Document::text(""),
                ));
                index += 1;
            } else {
                parts.push(Document::text(self.text(index)));
                index += 1;
            }
        }
        Document::concat(parts)
    }

    fn ends_group_with_comma(&self, index: usize, to: usize) -> bool {
        index + 1 == to
            && index > 0
            && self.text(index) == COMMA
            && text::ends_value(self.text(index - 1))
    }

    /// A bracket with its content: a block, a group, or a flat list.
    fn container(&self, open: usize, close: usize) -> Document {
        if close == open + 1 {
            return Document::text(format!("{}{}", self.text(open), self.text(close)));
        }
        let open_text = Document::text(self.text(open));
        let close_text = Document::text(self.text(close));
        if self.brackets.is_block_open(open) {
            return Document::concat(vec![
                open_text,
                Document::indent(self.items(open + 1, close, Context::Block)),
                self.separator(close - 1, close, Context::Block),
                close_text,
            ]);
        }
        if self.brackets.is_group(open) {
            return Document::group(Document::concat(vec![
                open_text,
                Document::indent(self.items(open + 1, close, Context::Group)),
                self.separator(close - 1, close, Context::Group),
                close_text,
            ]));
        }
        Document::concat(vec![
            open_text,
            self.items(open + 1, close, Context::Flat),
            self.separator(close - 1, close, Context::Flat),
            close_text,
        ])
    }

    fn separator(&self, prev: usize, next: usize, context: Context) -> Document {
        let before = &self.tokens[prev];
        let after = &self.tokens[next];
        if before.kind == Kind::LineComment {
            return self.line_break(prev, next);
        }
        if after.comment() {
            return if after.line == before.end_line() {
                Document::text(" ")
            } else {
                self.line_break(prev, next)
            };
        }
        if before.kind == Kind::BlockComment && after.line > before.end_line() {
            return self.line_break(prev, next);
        }
        if matches!(context, Context::Top | Context::Block) {
            return self.statement_separator(prev, next);
        }
        self.container_separator(prev, next, context)
    }
}

// Separators and line breaks.
impl<'a> DocBuilder<'a> {
    fn statement_separator(&self, prev: usize, next: usize) -> Document {
        if self.text(prev) == SEMICOLON
            || self.brackets.is_block_open(prev)
            || self.brackets.is_block_close(next)
        {
            return self.line_break(prev, next);
        }
        if self.brackets.is_block_close(prev) {
            return self.after_block(prev, next);
        }
        if self.brackets.is_block_open(next) {
            return Document::text(" ");
        }
        if self.starts_new_line(prev, next) {
            return self.line_break(prev, next);
        }
        self.spacing.between(prev, next)
    }

    fn after_block(&self, prev: usize, next: usize) -> Document {
        if BLOCK_FOLLOWERS.contains(&self.text(next)) {
            return Document::text(" ");
        }
        if NO_SPACE_BEFORE.contains(&self.text(next)) {
            return Document::text("");
        }
        if self.starts_new_line(prev, next) {
            return self.line_break(prev, next);
        }
        Document::text(" ")
    }

    /// Inside a group a break is allowed after an opener, after a comma and before a closer. An
    /// object that the author opened with a line break keeps it, so it stays broken.
    fn container_separator(&self, prev: usize, next: usize, context: Context) -> Document {
        if context == Context::Group {
            if self.text(prev) == OPEN_BRACE && self.starts_new_line(prev, next) {
                return self.line_break(prev, next);
            }
            if text::is_opener(self.text(prev)) {
                return bracket_edge(self.text(prev));
            }
            if text::is_closer(self.text(next)) {
                return bracket_edge(self.text(next));
            }
            if self.text(prev) == COMMA {
                return Document::line();
            }
        }
        self.spacing.between(prev, next)
    }

    fn starts_new_line(&self, prev: usize, next: usize) -> bool {
        self.tokens[next].line > self.tokens[prev].end_line()
    }

    /// A line break, with the blank lines the author kept, collapsed to the configured maximum.
    fn line_break(&self, prev: usize, next: usize) -> Document {
        let edge = text::is_opener(self.text(prev)) || text::is_closer(self.text(next));
        let blank = if edge {
            0
        } else {
            self.tokens[next]
                .line
                .saturating_sub(self.tokens[prev].end_line() + 1)
        };
        Document::concat(vec![
            Document::text("\n".repeat(blank.min(self.max_blank_lines))),
            Document::hard_line(),
        ])
    }

    fn text(&self, index: usize) -> &'a str {
        &self.tokens[index].text
    }
}

/// Braces get a space inside when flat, brackets and parentheses none.
fn bracket_edge(bracket: &str) -> Document {
    if bracket == OPEN_BRACE || bracket == CLOSE_BRACE {
        Document::line()
    } else {
        Document::soft_line()
    }
}
