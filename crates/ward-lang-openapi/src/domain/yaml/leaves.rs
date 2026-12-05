//! Reads the nodes that are not block collections: aliases, scalars and flow collections.

use super::nodes;
use super::parser::Parser;
use super::source::Res;
use super::syntax;
use ward_analysis_api::domain::ir::SyntaxNode;

const SINGLE: char = '\'';
const DOUBLE: char = '"';

impl Parser {
    /// Reads an alias, a block scalar, a flow collection, a quoted or plain scalar, or a mapping.
    pub(super) fn read_leaf(&mut self, parent_indent: isize, allow_block: bool) -> Res<SyntaxNode> {
        match self.peek() {
            '*' => self.alias_node(),
            '|' | '>' => self.block_scalar_node(parent_indent),
            '[' | '{' => self.flow_collection(),
            _ => self.scalar_or_mapping(parent_indent, allow_block),
        }
    }

    /// Fails when a block collection starts where only a value on the key's line may.
    pub(super) fn require_block(&self, allow_block: bool, message: &str) -> Res<()> {
        if allow_block { Ok(()) } else { Err(self.fail(message, self.pos)) }
    }

    fn block_scalar_node(&mut self, parent_indent: isize) -> Res<SyntaxNode> {
        let start = self.pos;
        let block = self.read_block_scalar(parent_indent)?;
        Ok(nodes::scalar(syntax::STRING, self.span(start, block.end), block.text))
    }

    fn flow_collection(&mut self) -> Res<SyntaxNode> {
        let collection = self.flow_node()?;
        self.end_of_value()?;
        Ok(collection)
    }

    fn scalar_or_mapping(&mut self, parent_indent: isize, allow_block: bool) -> Res<SyntaxNode> {
        let start = self.pos;
        let c = self.peek();
        let quoted = c == DOUBLE || c == SINGLE;
        let colon =
            if quoted { self.quoted_key_colon(start) } else { self.plain_key_colon(start) };
        if colon.is_some() {
            self.require_block(allow_block, "a mapping is not allowed here")?;
            return self.mapping(self.indent());
        }
        if !quoted {
            return self.read_plain(parent_indent);
        }
        let text = if c == DOUBLE { self.double_quoted()? } else { self.single_quoted()? };
        let node = nodes::scalar(syntax::STRING, self.span(start, self.pos), text);
        self.end_of_value()?;
        Ok(node)
    }

    fn alias_node(&mut self) -> Res<SyntaxNode> {
        let start = self.pos;
        let name = self.anchor_name()?;
        let node = self.expand(&name, self.span(start, self.pos))?;
        self.end_of_value()?;
        Ok(node)
    }

    fn end_of_value(&mut self) -> Res<()> {
        if self.skip_to_line_end() {
            Ok(())
        } else {
            Err(self.fail("unexpected text after the value", self.pos))
        }
    }
}
