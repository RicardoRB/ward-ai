//! The value that a return statement gives back, and the taint it carries when the value is split
//! over several blocks.

use super::analysis::Origins;
use super::sanitized::{sanitized, split_covers};
use super::spans::{contains, source_of};
use super::spec::TaintSpec;
use super::carried::Taint;
use crate::domain::flow::ReachingDefinitions;
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, FlowSiteKind, FlowStep, RETURNED_VALUE, Span, SyntaxNode,
};

const RETURN: &str = "return";
const RETURN_STATEMENT: &str = "returnStatement";
const TEXT: &str = "text";
const SEMICOLON: &str = ";";
const VALUE_INDEX: usize = 1;

/// The span of the value that `node` returns, when it is a return statement with a value.
pub(super) fn value(node: &SyntaxNode) -> Option<Span> {
    if node.children.len() <= VALUE_INDEX || !is_return(node) {
        return None;
    }
    let value = &node.children[VALUE_INDEX];
    (value.fields.get(TEXT).map(String::as_str) != Some(SEMICOLON)).then_some(value.span)
}

/// Every value that `graph` gives back, with the block that computes it: the value of each return
/// statement and each value marked as returned without one.
pub(super) fn values(graph: &ControlFlowGraph) -> impl Iterator<Item = (&BasicBlock, Span)> {
    graph.blocks().iter().flat_map(|block| {
        let written = block.nodes.iter().filter_map(value);
        let marked = block.sites.iter().filter(|site| site.name == RETURNED_VALUE).map(|site| site.span);
        written.chain(marked).map(move |value| (block, value))
    })
}

/// Whether some return of `graph` has a value.
pub(super) fn returns_value(graph: &ControlFlowGraph) -> bool {
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.nodes.iter())
        .any(|node| value(node).is_some())
}

/// Whether `node` is a return statement, as 0.12.x's `TaintReturns.isReturnStatement` reads it.
pub(super) fn is_return_statement(node: &SyntaxNode) -> bool {
    !node.children.is_empty() && is_return(node) || node.kind == RETURN_STATEMENT
}

/// The return statement `node` with only what this module reads of it: its mark and the span of its
/// value. `tokens`, the leaves of it that another reader needs, stay in their order, those of the
/// value below the value.
pub(super) fn slim(node: &SyntaxNode, tokens: Vec<SyntaxNode>) -> SyntaxNode {
    let mut slim = SyntaxNode::leaf(RETURN_STATEMENT, node.span);
    if let Some(value) = value(node) {
        let (inside, after): (Vec<SyntaxNode>, Vec<SyntaxNode>) = tokens.into_iter().partition(|token| contains(value, token.span));
        let keyword = SyntaxNode::leaf("", node.span);
        let held = SyntaxNode { children: inside.into(), ..SyntaxNode::leaf("", value) };
        slim.children = [keyword, held].into_iter().chain(after).collect::<Vec<_>>().into();
    }
    slim
}

fn is_return(node: &SyntaxNode) -> bool {
    node.kind == RETURN_STATEMENT
        || node
            .children
            .first()
            .is_some_and(|first| first.fields.get(TEXT).map(String::as_str) == Some(RETURN))
}

/// What the analysis of a body knows when it looks at a split return.
pub(super) struct Flow<'a> {
    pub reaching: &'a ReachingDefinitions,
    pub origins: &'a Origins,
    pub spec: &'a TaintSpec,
}

/// The taint of the part of a split return value that sits in a block other than the return's.
pub(super) fn split_taint(
    graph: &ControlFlowGraph,
    block: &BasicBlock,
    value: Span,
    flow: &Flow,
) -> Option<Taint> {
    graph
        .blocks()
        .iter()
        .filter(|other| other.id != block.id)
        .find_map(|other| {
            from_source(block, value, other, flow).or_else(|| from_read(block, value, other, flow))
        })
}

fn in_operand(block: &BasicBlock, value: Span, span: Span) -> bool {
    contains(value, span) && split_covers(block, span)
}

fn from_source(block: &BasicBlock, value: Span, other: &BasicBlock, flow: &Flow) -> Option<Taint> {
    other
        .sites
        .iter()
        .filter(|site| in_operand(block, value, site.span))
        .filter(|site| site.kind != FlowSiteKind::Parameter)
        .filter(|site| !sanitized(other, site.span, flow.spec))
        .find_map(|site| {
            source_of(site, flow.spec).map(|entry| {
                let step = FlowStep {
                    span: site.span,
                    message: format!("source: {}", site.name),
                    file: None,
                };
                Taint::new(site.name.clone(), vec![step], &entry.assumptions)
            })
        })
}

fn from_read(block: &BasicBlock, value: Span, other: &BasicBlock, flow: &Flow) -> Option<Taint> {
    flow.reaching
        .uses()
        .iter()
        .filter(|use_| use_.block == other.id && use_.access.kind == AccessKind::Read)
        .filter(|use_| in_operand(block, value, use_.access.span))
        .filter(|use_| !sanitized(other, use_.access.span, flow.spec))
        .flat_map(|use_| flow.reaching.reaching(use_).iter())
        .find_map(|definition| flow.origins.get(&definition.key()).cloned())
}
