//! Where the values of one source go, not whether they reach a sink: the places that the source
//! taints, and every read of a tainted variable. A rule that must know all the uses of a value
//! reads this and classifies each use itself.
//!
//! A method that returns a value of the source is a source for its callers, as in `file`, so the
//! values that cross a call are followed too: the call is an origin of its own.

use super::entry::TaintEntry;
use super::file::prepare;
use super::origins;
use super::spans::{has_source, source_of};
use super::spec::TaintSpec;
use crate::domain::flow::ReachingDefinitions;
use ward_analysis_api::domain::ir::{AccessKind, BasicBlock, ControlFlowGraph, FlowSite, Span};

const NEUTRAL: &str = "ward:other-origin";

/// One place that produces a value of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// The index of the graph of the origin among the graphs given.
    pub graph: usize,
    /// The call that produces the value.
    pub site: FlowSite,
    /// Whether the call is to a method that returns a value of the source, not a call that the
    /// specification names.
    pub derived: bool,
}

/// One read of a variable that holds a value of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    /// The index of the graph of the read among the graphs given.
    pub graph: usize,
    /// Where the variable is read.
    pub span: Span,
    /// Where the value that the variable holds came from.
    pub origin: Span,
}

/// What the source reaches: every origin and every read, in graph and source order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// The places that produce a value of the source.
    pub origins: Vec<Origin>,
    /// The reads of a variable that holds such a value.
    pub reads: Vec<Read>,
}

/// Follows the source through the graphs of a file.
///
/// `extra` holds more sources, followed whatever the choice of `only`; `only` is the call that is
/// the only origin the specification names (by its span): the other calls that match a source are
/// not followed, so one result describes one value.
#[must_use]
pub fn of(
    graphs: &[ControlFlowGraph],
    spec: &TaintSpec,
    extra: &[TaintEntry],
    only: Option<Span>,
) -> Found {
    let own: Vec<ControlFlowGraph> = match only {
        Some(span) => graphs
            .iter()
            .map(|graph| neutral(graph, spec, span))
            .collect(),
        None => graphs.to_vec(),
    };
    let mut widened = spec.clone();
    widened.sources.extend(extra.iter().cloned());
    let (prepared, effective) = prepare(&own, &[], &widened);
    let mut found = Found::default();
    for (index, graph) in prepared.iter().enumerate() {
        if has_source(graph, &effective) {
            found
                .origins
                .extend(origins_of(index, graph, spec, &effective));
            found.reads.extend(reads_of(index, graph, &effective));
        }
    }
    found
}

fn origins_of(
    index: usize,
    graph: &ControlFlowGraph,
    spec: &TaintSpec,
    effective: &TaintSpec,
) -> Vec<Origin> {
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.sites.iter())
        .filter(|site| source_of(site, effective).is_some())
        .map(|site| Origin {
            graph: index,
            site: site.clone(),
            derived: !spec.sources.iter().any(|entry| entry.matches(site)),
        })
        .collect()
}

fn reads_of(index: usize, graph: &ControlFlowGraph, effective: &TaintSpec) -> Vec<Read> {
    let reaching = ReachingDefinitions::of(graph);
    let tainted = origins::of(graph, &reaching, effective);
    let mut reads = Vec::new();
    for access_use in reaching.uses() {
        if access_use.access.kind != AccessKind::Read {
            continue;
        }
        let mut seen: Vec<Span> = Vec::new();
        for definition in reaching.reaching(access_use) {
            let Some(taint) = tainted.get(&definition.key()) else {
                continue;
            };
            let Some(first) = taint.path.first() else {
                continue;
            };
            if !seen.contains(&first.span) {
                seen.push(first.span);
                reads.push(Read {
                    graph: index,
                    span: access_use.access.span,
                    origin: first.span,
                });
            }
        }
    }
    reads
}

/// The graph with every call that matches a source of the spec renamed, but the one at `span`.
fn neutral(graph: &ControlFlowGraph, spec: &TaintSpec, span: Span) -> ControlFlowGraph {
    let blocks: Vec<BasicBlock> = graph
        .blocks()
        .iter()
        .map(|block| BasicBlock {
            sites: block
                .sites
                .iter()
                .map(|site| neutral_site(site, spec, span))
                .collect(),
            ..block.clone()
        })
        .collect();
    ControlFlowGraph::new(
        graph.body(),
        graph.span(),
        blocks,
        graph.entry(),
        graph.exit(),
    )
    .unwrap_or_else(|_| graph.clone())
}

fn neutral_site(site: &FlowSite, spec: &TaintSpec, span: Span) -> FlowSite {
    let other = site.span != span && spec.sources.iter().any(|entry| entry.matches(site));
    if !other {
        return site.clone();
    }
    FlowSite {
        name: NEUTRAL.to_owned(),
        receiver_type: None,
        ..site.clone()
    }
}
