//! Reads block mappings and block sequences, which nest by indentation.

use super::entries::Entries;
use super::nodes;
use super::parser::Parser;
use super::source::Res;
use super::syntax;
use ward_analysis_api::domain::ir::SyntaxNode;

const MERGE: &str = "<<";
const SINGLE: char = '\'';
const DOUBLE: char = '"';
const COLON: char = ':';

impl Parser {
    /// Reads the block sequence whose first `-` is at the cursor, at indentation `indent`.
    pub(super) fn sequence(&mut self, indent: isize) -> Res<SyntaxNode> {
        let mut items = Vec::new();
        let start = self.pos;
        loop {
            self.pos += 1;
            items.push(self.item(indent)?);
            if !(self.next_at(indent)? && self.sequence_entry_at(self.pos)) {
                break;
            }
        }
        let first = self.span(start, start + 1);
        let whole = items.last().map_or(first, |last| nodes::cover(&first, &last.span));
        Ok(nodes::array(items, whole))
    }

    /// Reads the block mapping whose first key is at the cursor, at indentation `indent`.
    pub(super) fn mapping(&mut self, indent: isize) -> Res<SyntaxNode> {
        let mut entries = Entries::default();
        loop {
            self.add_entry(&mut entries, indent)?;
            if !self.mapping_continues(indent)? {
                break;
            }
        }
        Ok(entries.build(None))
    }

    fn item(&mut self, indent: isize) -> Res<SyntaxNode> {
        if self.skip_to_line_end() {
            let after = self.pos;
            self.skip_blank()?;
            if self.eof() || self.indent() <= indent || self.at_document_marker() {
                return Ok(nodes::null_at(self.span(after, after)));
            }
        }
        self.node(indent, true)
    }

    fn add_entry(&mut self, entries: &mut Entries, indent: isize) -> Res<()> {
        let key_start = self.pos;
        let plain_key = self.peek() != DOUBLE && self.peek() != SINGLE;
        let key = self.block_key()?;
        let value = self.block_value(indent)?;
        let merge = plain_key && key.fields.get(syntax::VALUE).is_some_and(|name| name == MERGE);
        if merge {
            entries.merge(&value, key_start)
        } else {
            entries.add(&self.src, key, value)
        }
    }

    fn mapping_continues(&mut self, indent: isize) -> Res<bool> {
        if !self.next_at(indent)? {
            return Ok(false);
        }
        if self.sequence_entry_at(self.pos) {
            let message = "a sequence entry cannot follow a mapping at the same level";
            return Err(self.fail(message, self.pos));
        }
        Ok(true)
    }

    /// Moves to the next line with content; tells whether it is another entry at `indent`.
    fn next_at(&mut self, indent: isize) -> Res<bool> {
        self.skip_blank()?;
        if self.eof() || self.at_document_marker() || self.indent() < indent {
            return Ok(false);
        }
        if self.indent() > indent {
            return Err(self.fail("unexpected indentation", self.pos));
        }
        Ok(true)
    }

    /// Reads a key and the colon after it, and leaves the cursor after the colon.
    fn block_key(&mut self) -> Res<SyntaxNode> {
        let start = self.pos;
        let c = self.peek();
        let quoted = c == DOUBLE || c == SINGLE;
        let name = if quoted { self.quoted_key(c)? } else { self.plain_key_text(start)? };
        let end = if quoted { self.pos } else { start + name.chars().count() };
        if quoted {
            self.skip_spaces();
        } else if let Some(colon) = self.plain_key_colon(start) {
            self.pos = colon;
        }
        if self.peek() != COLON {
            return Err(self.fail("expected ':' after the key", self.pos));
        }
        self.pos += 1;
        let span = self.span(start, end);
        Ok(if quoted { nodes::key(span, name) } else { nodes::plain_key(span, name) })
    }

    fn quoted_key(&mut self, quote: char) -> Res<String> {
        if quote == DOUBLE { self.double_quoted() } else { self.single_quoted() }
    }

    /// The text of the plain key at `start`, without the spaces before its colon.
    fn plain_key_text(&self, start: usize) -> Res<String> {
        let Some(colon) = self.plain_key_colon(start) else {
            return Err(self.fail("expected a key followed by ':'", start));
        };
        let mut trimmed = colon;
        while trimmed > start && self.char_at(trimmed - 1) == ' ' {
            trimmed -= 1;
        }
        Ok(self.slice(start, trimmed))
    }

    fn block_value(&mut self, indent: isize) -> Res<SyntaxNode> {
        self.skip_spaces();
        if !self.skip_to_line_end() {
            return self.node(indent, false);
        }
        let after = self.pos;
        self.skip_blank()?;
        let empty = nodes::null_at(self.span(after, after));
        if self.eof() || self.at_document_marker() {
            return Ok(empty);
        }
        if self.indent() > indent {
            return self.node(indent, true);
        }
        if self.indent() == indent && self.sequence_entry_at(self.pos) {
            return self.sequence(indent);
        }
        Ok(empty)
    }
}
