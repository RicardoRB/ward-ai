//! Reads plain block scalars, which can continue over several lines.

use super::cursor::{is_break, is_space};
use super::nodes;
use super::parser::Parser;
use super::scalars::kind_of;
use super::source::Res;
use ward_analysis_api::domain::ir::SyntaxNode;

impl Parser {
    /// Reads the plain scalar at the cursor; later lines belong to it if indented past the parent.
    pub(super) fn read_plain(&mut self, parent_indent: isize) -> Res<SyntaxNode> {
        let start = self.pos;
        let mut end = self.plain_line_end(start);
        let mut text = self.slice(start, end);
        if self.plain_continues(end) {
            end = self.plain_continuation(&mut text, end, parent_indent)?;
        }
        self.pos = end;
        let kind = kind_of(&text);
        Ok(nodes::scalar(kind, self.span(start, end), text))
    }

    /// Tells whether more text can follow a plain scalar that ended at `end`.
    fn plain_continues(&self, end: usize) -> bool {
        let next = self.skip_indent(end);
        next < self.src.chars.len() && self.char_at(next) != '#'
    }

    fn skip_indent(&self, from: usize) -> usize {
        let mut at = from;
        while is_space(self.char_at(at)) {
            at += 1;
        }
        at
    }

    /// Folds the lines after the first into `text`; returns where the scalar ends.
    fn plain_continuation(
        &self,
        text: &mut String,
        first_end: usize,
        parent_indent: isize,
    ) -> Res<usize> {
        let mut end = first_end;
        let mut probe = first_end;
        let mut blanks = 0;
        loop {
            let line_start = self.plain_next_line(probe);
            let content = self.skip_indent(line_start);
            if content >= self.src.chars.len() {
                return Ok(end);
            }
            if is_break(self.char_at(content)) {
                blanks += 1;
                probe = content;
                continue;
            }
            if self.ends_plain(line_start, content, parent_indent) {
                return Ok(end);
            }
            if self.plain_key_colon(content).is_some() {
                let message = "a mapping is not allowed inside a multi-line value";
                return Err(self.fail(message, content));
            }
            end = self.plain_line_end(content);
            text.push_str(&if blanks == 0 { " ".to_owned() } else { "\n".repeat(blanks) });
            text.push_str(&self.slice(content, end));
            blanks = 0;
            probe = end;
            if !self.plain_continues(end) {
                return Ok(end);
            }
        }
    }

    fn ends_plain(&self, line_start: usize, content: usize, parent_indent: isize) -> bool {
        (content - line_start) as isize <= parent_indent
            || self.char_at(content) == '#'
            || self.marker_at(line_start)
    }

    /// The start of the line after the one that `from` is on.
    fn plain_next_line(&self, from: usize) -> usize {
        let mut at = from;
        while at < self.src.chars.len() && !is_break(self.char_at(at)) {
            at += 1;
        }
        if self.char_at(at) == '\r' && self.char_at(at + 1) == '\n' {
            at + 2
        } else {
            at + 1
        }
    }

    /// The end of the plain text on the line from `from`: before a comment or a break.
    fn plain_line_end(&self, from: usize) -> usize {
        let mut end = from;
        let mut last = from;
        while end < self.src.chars.len() && !is_break(self.char_at(end)) {
            if self.char_at(end) == '#' && end > from && self.is_blank_at(end - 1) {
                return last;
            }
            if !is_space(self.char_at(end)) {
                last = end + 1;
            }
            end += 1;
        }
        last
    }
}
