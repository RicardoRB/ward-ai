//! Builds the control-flow graph of one body, block by block.

use super::cfg_frames::{Frame, FrameKind, NO_BLOCK};
use super::cfg_jumps::ControlFlowJumps;
use super::cfg_tries::ControlFlowTries;
use super::compaction::compact;
use super::flow::{
    FlowEdge, FlowEdgeKind, FlowSite, FlowSites, VariableAccess, VariableAccesses,
};
use super::flow_graph::ControlFlowGraph;
use super::span::Span;
use super::syntax::SyntaxNode;
use crate::domain::error::InvalidArgument;

/// Collects the nodes and edges of one body. Block 0 is the entry and block 1 the exit.
pub struct ControlFlowBuilder {
    pub(super) nodes: Vec<Vec<SyntaxNode>>,
    pub(super) edges: Vec<Vec<FlowEdge>>,
    accesses: Vec<Vec<VariableAccess>>,
    sites: Vec<Vec<FlowSite>>,
    finder: Box<dyn VariableAccesses>,
    recorder: Box<dyn FlowSites>,
    pub(super) frames: Vec<Frame>,
    current: usize,
}

struct NoAccesses;

impl VariableAccesses for NoAccesses {
    fn of(&self, _node: &SyntaxNode) -> Vec<VariableAccess> {
        Vec::new()
    }
}

struct NoSites;

impl FlowSites for NoSites {
    fn of(&self, _node: &SyntaxNode) -> Vec<FlowSite> {
        Vec::new()
    }
}

impl Default for ControlFlowBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl ControlFlowBuilder {
    /// The id of the entry block.
    pub const ENTRY: usize = 0;
    /// The id of the exit block.
    pub const EXIT: usize = 1;

    /// A builder that records no variable accesses and no sites.
    #[must_use]
    pub fn new() -> Self {
        Self::with(Box::new(NoAccesses), Box::new(NoSites))
    }

    /// A builder that asks `finder` and `recorder` for what each added node does.
    #[must_use]
    pub fn with(finder: Box<dyn VariableAccesses>, recorder: Box<dyn FlowSites>) -> Self {
        let mut builder = Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            accesses: Vec::new(),
            sites: Vec::new(),
            finder,
            recorder,
            frames: vec![Frame::of(FrameKind::Function, None, NO_BLOCK, NO_BLOCK)],
            current: Self::ENTRY,
        };
        builder.new_block();
        builder.new_block();
        builder
    }

    /// A new empty block and its id.
    pub fn new_block(&mut self) -> usize {
        self.nodes.push(Vec::new());
        self.edges.push(Vec::new());
        self.accesses.push(Vec::new());
        self.sites.push(Vec::new());
        self.nodes.len() - 1
    }

    /// The block that receives the next node.
    #[must_use]
    pub const fn current(&self) -> usize {
        self.current
    }

    /// Makes `block` the current one.
    pub const fn move_to(&mut self, block: usize) {
        self.current = block;
    }

    /// Adds a node to the current block; a node that may throw also gets its exception edge.
    pub fn add(&mut self, node: SyntaxNode, may_throw: bool) {
        self.accesses[self.current].extend(self.finder.of(&node));
        self.sites[self.current].extend(self.recorder.of(&node));
        self.nodes[self.current].push(node);
        if may_throw && self.catches_raise() {
            self.propagate(self.current, FlowEdgeKind::Exception);
        }
    }

    /// Adds accesses and sites to the current block.
    pub fn record(&mut self, found: Vec<VariableAccess>, recorded: Vec<FlowSite>) {
        self.accesses[self.current].extend(found);
        self.sites[self.current].extend(recorded);
    }

    /// Adds an edge unless the same edge is already there.
    pub fn edge(&mut self, from: usize, to: usize, kind: FlowEdgeKind) {
        let edge = FlowEdge { target: to, kind };
        if !self.edges[from].contains(&edge) {
            self.edges[from].push(edge);
        }
    }

    /// Adds the true and false edges of the current block.
    pub fn branch(&mut self, if_true: usize, if_false: usize) {
        self.edge(self.current, if_true, FlowEdgeKind::True);
        self.edge(self.current, if_false, FlowEdgeKind::False);
    }

    /// Ends the body: the current block falls to the exit and the unreachable empty blocks go.
    ///
    /// # Errors
    /// Fails only when the graph breaks its own rule, which a builder never makes.
    pub fn build(mut self, body: &str, span: Span) -> Result<ControlFlowGraph, InvalidArgument> {
        self.edge(self.current, Self::EXIT, FlowEdgeKind::Normal);
        let blocks = compact(&self.nodes, &self.edges, &self.accesses, &self.sites);
        ControlFlowGraph::new(body, span, blocks, Self::ENTRY, Self::EXIT)
    }

    /// The `break`, `continue` and `yield` jumps.
    pub const fn jumps(&mut self) -> ControlFlowJumps<'_> {
        ControlFlowJumps::new(self)
    }

    /// The `try`, `catch`, `finally`, `return` and `throw` constructs.
    pub const fn tries(&mut self) -> ControlFlowTries<'_> {
        ControlFlowTries::new(self)
    }
}
