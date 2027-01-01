//! The graphs and call sites that the tests of method resolution build by hand.

use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, Span};

/// The body `body` with `sites` in its entry block.
pub(super) fn graph(body: &str, sites: Vec<FlowSite>) -> ControlFlowGraph {
    let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
    blocks[0].sites = sites;
    ControlFlowGraph::new(body, Span::NOWHERE, blocks, 0, 1).unwrap()
}

/// A call of `name` with one argument, on a receiver that nothing says anything about.
pub(super) fn call(name: &str) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Call,
        name: name.into(),
        qualifier: Default::default(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: vec![Span::NOWHERE].into(),
        span: Span::NOWHERE,
    }
}
