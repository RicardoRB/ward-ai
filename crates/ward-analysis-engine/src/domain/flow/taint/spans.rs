//! Where a span sits among the nodes and sites of a graph, and the entries that match a site.

use super::entry::TaintEntry;
use super::spec::TaintSpec;
use ward_analysis_api::domain::ir::{
    BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, Span, SyntaxNode,
};

/// Whether `outer` covers `inner`.
pub(super) fn contains(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// The first node of `block` that covers `span`.
pub(super) fn node_containing(block: &BasicBlock, span: Span) -> Option<&SyntaxNode> {
    block.nodes.iter().find(|node| contains(node.span, span))
}

/// The first source entry that matches `site`.
pub(super) fn source_of<'a>(site: &FlowSite, spec: &'a TaintSpec) -> Option<&'a TaintEntry> {
    spec.sources.iter().find(|entry| entry.matches(site))
}

/// The first sink entry that matches `site`.
pub(super) fn sink_of<'a>(site: &FlowSite, spec: &'a TaintSpec) -> Option<&'a TaintEntry> {
    spec.sinks.iter().find(|entry| entry.matches(site))
}

fn any_site(graph: &ControlFlowGraph, test: impl Fn(&FlowSite) -> bool) -> bool {
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.sites.iter())
        .any(test)
}

/// Whether some site of `graph` is a source of `spec`.
pub(super) fn has_source(graph: &ControlFlowGraph, spec: &TaintSpec) -> bool {
    any_site(graph, |site| source_of(site, spec).is_some())
}

/// Whether some site of `graph` is a sink of `spec`.
pub(super) fn has_sink(graph: &ControlFlowGraph, spec: &TaintSpec) -> bool {
    any_site(graph, |site| sink_of(site, spec).is_some())
}

/// Whether a sink of `spec` may receive a value in `graph`: it has a sink, or a parameter sink.
pub(super) fn may_reach_sink(graph: &ControlFlowGraph, spec: &TaintSpec) -> bool {
    has_sink(graph, spec)
        || spec
            .sinks
            .iter()
            .any(|entry| entry.kind == FlowSiteKind::Parameter)
}
