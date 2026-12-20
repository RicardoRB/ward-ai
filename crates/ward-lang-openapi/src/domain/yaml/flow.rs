//! Reads flow collections (`[a, b]` and `{a: b}`), which is all JSON uses.

use super::cursor::{is_break, is_space};
use super::entries::Entries;
use super::nodes;
use super::parser::{Parser, MAX_DEPTH};
use super::scalars::kind_of;
use super::source::Res;
use super::syntax;
use ward_analysis_api::domain::ir::SyntaxNode;

const SEQUENCE_END: char = ']';
const MAPPING_END: char = '}';
const DOUBLE: char = '"';
const SINGLE: char = '\'';
const COLON: char = ':';
const COMMA: char = ',';
const UNSUPPORTED_KEYS: &str = "[{*&!";
const INDICATORS: &str = ",[]{}";

/// Tells whether the character ends a flow entry or collection, or the text.
pub(super) fn is_flow_end(c: char) -> bool {
    matches!(c, ',' | ']' | '}' | '\0')
}

impl Parser {
    /// Reads one flow node at the cursor, skipping the space before it.
    pub(super) fn flow_node(&mut self) -> Res<SyntaxNode> {
        self.flow_skip_space();
        self.flow_depth += 1;
        if self.flow_depth > MAX_DEPTH {
            return Err(self.fail("the document is nested too deeply", self.pos));
        }
        let node = self.flow_value()?;
        self.flow_depth -= 1;
        Ok(node)
    }

    fn flow_value(&mut self) -> Res<SyntaxNode> {
        let start = self.pos;
        match self.peek() {
            '&' => {
                let name = self.anchor_name()?;
                let node = self.flow_node()?;
                self.anchors.define(name, node.clone());
                Ok(node)
            }
            '*' => {
                let name = self.anchor_name()?;
                self.expand(&name, self.span(start, self.pos))
            }
            '[' => self.flow_sequence(),
            '{' => self.flow_mapping(),
            DOUBLE => {
                let text = self.double_quoted()?;
                Ok(self.flow_quoted(start, text))
            }
            SINGLE => {
                let text = self.single_quoted()?;
                Ok(self.flow_quoted(start, text))
            }
            '!' => Err(self.fail("tags are not supported", start)),
            _ => self.flow_plain(),
        }
    }

    fn flow_sequence(&mut self) -> Res<SyntaxNode> {
        let start = self.pos;
        self.pos += 1;
        let mut items = Vec::new();
        loop {
            self.flow_skip_space();
            if self.peek() == SEQUENCE_END {
                self.pos += 1;
                return Ok(nodes::array(items, self.span(start, self.pos)));
            }
            items.push(self.flow_node()?);
            self.flow_skip_space();
            if self.peek() == COLON {
                let message = "a single pair inside a sequence is not supported";
                return Err(self.fail(message, self.pos));
            }
            self.flow_separator(SEQUENCE_END, "expected ',' or ']'")?;
        }
    }

    fn flow_mapping(&mut self) -> Res<SyntaxNode> {
        let start = self.pos;
        self.pos += 1;
        let mut entries = Entries::default();
        loop {
            self.flow_skip_space();
            if self.peek() == MAPPING_END {
                self.pos += 1;
                return Ok(entries.build(Some(self.span(start, self.pos))));
            }
            self.flow_entry(&mut entries)?;
            self.flow_skip_space();
            self.flow_separator(MAPPING_END, "expected ',' or '}'")?;
        }
    }

    /// Moves past the comma after an entry, or leaves the closing character for the caller.
    fn flow_separator(&mut self, close: char, message: &str) -> Res<()> {
        if self.peek() == COMMA {
            self.pos += 1;
        } else if self.peek() != close {
            return Err(self.fail(message, self.pos));
        }
        Ok(())
    }

    fn flow_entry(&mut self, entries: &mut Entries) -> Res<()> {
        let key = self.flow_key()?;
        self.flow_skip_space();
        let value = if self.peek() == COLON {
            self.pos += 1;
            self.flow_skip_space();
            if is_flow_end(self.peek()) { self.null_here() } else { self.flow_node()? }
        } else {
            self.null_here()
        };
        entries.add(&self.src, key, value)
    }
}

/// The scalars and keys of flow collections.
impl Parser {
    fn flow_quoted(&self, start: usize, value: String) -> SyntaxNode {
        nodes::scalar(syntax::STRING, self.span(start, self.pos), value)
    }

    fn flow_key(&mut self) -> Res<SyntaxNode> {
        let key_start = self.pos;
        let first = self.peek();
        let (name, plain) = if first == DOUBLE {
            (self.double_quoted()?, false)
        } else if first == SINGLE {
            (self.single_quoted()?, false)
        } else if UNSUPPORTED_KEYS.contains(first) {
            return Err(self.fail("this kind of key is not supported", key_start));
        } else {
            let name = self.flow_text()?;
            if name.is_empty() {
                return Err(self.fail("expected a key", key_start));
            }
            (name, true)
        };
        let span = self.span(key_start, self.pos);
        Ok(if plain { nodes::plain_key(span, name) } else { nodes::key(span, name) })
    }

    fn flow_plain(&mut self) -> Res<SyntaxNode> {
        let start = self.pos;
        let value = self.flow_text()?;
        let kind = kind_of(&value);
        Ok(nodes::scalar(kind, self.span(start, self.pos), value))
    }

    fn null_here(&self) -> SyntaxNode {
        nodes::null_at(self.span(self.pos, self.pos))
    }

    /// Reads a plain scalar of the flow context and leaves the cursor at its end.
    fn flow_text(&mut self) -> Res<String> {
        let start = self.pos;
        let mut end = start;
        while end < self.src.chars.len() && !self.ends_flow_plain(end) {
            end += 1;
        }
        let mut trimmed = end;
        while trimmed > start && is_space(self.char_at(trimmed - 1)) {
            trimmed -= 1;
        }
        self.pos = trimmed;
        if trimmed == start && !is_flow_end(self.peek()) {
            return Err(self.fail("unexpected character", start));
        }
        Ok(self.slice(start, trimmed))
    }

    /// Moves past spaces, line breaks and comments, which flow collections may hold anywhere.
    fn flow_skip_space(&mut self) {
        while !self.eof() {
            let c = self.peek();
            if is_space(c) || is_break(c) {
                self.pos += 1;
            } else if c == '#' && self.is_blank_before(self.pos) {
                while !self.at_line_end() {
                    self.pos += 1;
                }
            } else {
                return;
            }
        }
    }

    fn ends_flow_plain(&self, at: usize) -> bool {
        let c = self.char_at(at);
        let next = self.char_at(at + 1);
        let colon = c == ':' && (self.is_blank_at(at + 1) || INDICATORS.contains(next));
        let comment = c == '#' && at > 0 && self.is_blank_at(at - 1);
        INDICATORS.contains(c) || colon || comment || is_break(c)
    }
}
