//! The control-flow graph of one body.

use super::flow::{FlowEdge, FlowSite, VariableAccess};
use super::span::Span;
use super::syntax::SyntaxNode;
use crate::domain::error::InvalidArgument;

/// A run of nodes with the edges that leave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicBlock {
    /// The index of the block in its graph.
    pub id: usize,
    /// The nodes the block runs.
    pub nodes: std::sync::Arc<[SyntaxNode]>,
    /// The edges that leave the block.
    pub successors: Vec<FlowEdge>,
    /// The variable accesses of the block.
    pub accesses: Vec<VariableAccess>,
    /// The sites of the block.
    pub sites: Vec<FlowSite>,
}

impl BasicBlock {
    /// A block with no accesses and no sites.
    #[must_use]
    pub fn plain(id: usize, nodes: Vec<SyntaxNode>, successors: Vec<FlowEdge>) -> Self {
        Self {
            id,
            nodes: nodes.into(),
            successors,
            accesses: Vec::new(),
            sites: Vec::new(),
        }
    }
}

/// The blocks of one body, with its distinct entry and exit blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlFlowGraph {
    body: std::sync::Arc<str>,
    span: Span,
    // Shared: a graph is never changed, and the passes that rewrite one copy only what they change.
    blocks: std::sync::Arc<[BasicBlock]>,
    entry: usize,
    exit: usize,
}

impl ControlFlowGraph {
    /// A graph, or the rule it breaks.
    ///
    /// # Errors
    /// Fails when the entry and the exit are not two distinct blocks, each at its own index.
    pub fn new(
        body: impl Into<String>,
        span: Span,
        blocks: Vec<BasicBlock>,
        entry: usize,
        exit: usize,
    ) -> Result<Self, InvalidArgument> {
        if entry == exit || !is_block(&blocks, entry) || !is_block(&blocks, exit) {
            return Err(InvalidArgument::new(
                "entry and exit must be two distinct blocks",
            ));
        }
        Ok(Self {
            body: body.into().into(),
            span,
            blocks: blocks.into(),
            entry,
            exit,
        })
    }

    /// The name of the body.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// Where the body is.
    #[must_use]
    pub const fn span(&self) -> Span {
        self.span
    }

    /// The blocks, by id.
    #[must_use]
    pub fn blocks(&self) -> &[BasicBlock] {
        &self.blocks
    }

    /// The id of the entry block.
    #[must_use]
    pub const fn entry(&self) -> usize {
        self.entry
    }

    /// The id of the exit block.
    #[must_use]
    pub const fn exit(&self) -> usize {
        self.exit
    }
}

fn is_block(blocks: &[BasicBlock], index: usize) -> bool {
    blocks.get(index).is_some_and(|block| block.id == index)
}
