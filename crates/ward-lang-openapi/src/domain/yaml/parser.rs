//! The parser state and the top of the grammar: documents, properties and the node dispatch.

use super::anchors::Anchors;
use super::nodes;
use super::source::{Res, Source};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The deepest nesting of collections that is read.
pub(super) const MAX_DEPTH: usize = 256;
const START: &str = "---";
const END: &str = "...";

/// A YAML reader over one text; its methods are spread over the modules of this folder.
pub(super) struct Parser {
    pub(super) src: Source,
    pub(super) pos: usize,
    pub(super) anchors: Anchors,
    depth: usize,
    pub(super) flow_depth: usize,
}

impl Parser {
    pub(super) fn new(src: Source) -> Self {
        let pos = src.start;
        Self {
            src,
            pos,
            anchors: Anchors::default(),
            depth: 0,
            flow_depth: 0,
        }
    }

    pub(super) fn document(&mut self) -> Res<SyntaxNode> {
        self.skip_blank()?;
        if self.peek() == '%' && self.indent() == 0 {
            return Err(self.fail("YAML directives are not supported", self.pos));
        }
        if self.marker(START) {
            self.pos += START.len();
            if self.skip_to_line_end() {
                self.skip_blank()?;
            }
        }
        if self.eof() {
            return Err(self.fail("the document is empty", self.src.start));
        }
        let root = self.node(-1, true)?;
        self.end_of_document()?;
        Ok(root)
    }

    /// Accepts an end marker and trailing blanks; anything else after the document is an error.
    fn end_of_document(&mut self) -> Res<()> {
        self.skip_blank()?;
        if self.marker(END) {
            self.pos += END.len();
            self.skip_blank()?;
        }
        if self.eof() {
            return Ok(());
        }
        let message = if self.at_document_marker() {
            "more than one document in a file is not supported"
        } else {
            "unexpected content after the end of the document"
        };
        Err(self.fail(message, self.pos))
    }

    fn marker(&self, text: &str) -> bool {
        self.at_document_marker() && self.starts_with(text, self.pos)
    }

    /// Reads a node whose first character is at the cursor.
    pub(super) fn node(&mut self, parent_indent: isize, allow_block: bool) -> Res<SyntaxNode> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.fail("the document is nested too deeply", self.pos));
        }
        let node = self.properties(parent_indent, allow_block)?;
        self.depth -= 1;
        Ok(node)
    }

    fn properties(&mut self, parent_indent: isize, same_line_block: bool) -> Res<SyntaxNode> {
        if self.peek() != '&' {
            return self.untagged(parent_indent, same_line_block);
        }
        let anchor = self.anchor_name()?;
        let mut allow_block = same_line_block;
        if self.skip_to_line_end() {
            let after = self.pos;
            self.skip_blank()?;
            if self.is_empty_anchor(parent_indent) {
                return Ok(nodes::null_at(self.span(after, after)));
            }
            allow_block = true;
        }
        let node = self.untagged(parent_indent, allow_block)?;
        self.anchors.define(anchor, node.clone());
        Ok(node)
    }

    /// Tells whether an anchor on its own line has no node under it.
    fn is_empty_anchor(&self, parent_indent: isize) -> bool {
        self.eof() || self.indent() <= parent_indent || self.at_document_marker()
    }

    fn untagged(&mut self, parent_indent: isize, allow_block: bool) -> Res<SyntaxNode> {
        if self.peek() == '!' {
            return Err(self.fail("tags are not supported", self.pos));
        }
        self.body(parent_indent, allow_block)
    }

    fn body(&mut self, parent_indent: isize, allow_block: bool) -> Res<SyntaxNode> {
        let start = self.pos;
        if self.sequence_entry_at(start) {
            self.require_block(allow_block, "a sequence entry is not allowed here")?;
            return self.sequence(self.indent());
        }
        if self.peek() == '?' && self.is_blank_at(start + 1) {
            return Err(self.fail("complex mapping keys are not supported", start));
        }
        self.read_leaf(parent_indent, allow_block)
    }
}
