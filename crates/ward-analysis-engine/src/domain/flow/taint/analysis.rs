//! Finds, within one function's control-flow graph, the values from a source that reach an
//! argument guarded by a sink. A finding's path lists the source, each write that propagated the
//! value, and the sink, in that order. Blocks and sites are visited in order, so the same source
//! text and specification always give the same findings and paths.

use super::file::TaintFinding;
use super::guarded::GuardedArgument;
use super::returns::{self, Flow};
use super::spans::{has_sink, has_source, sink_of};
use super::spec::TaintSpec;
use super::carried::Taint;
use super::origins;
use crate::domain::flow::ReachingDefinitions;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SUCCESS_EXIT, BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, FlowStep, Span};

/// The taint of each tainted write of a graph, by the place of the write.
pub(super) type Origins = BTreeMap<(usize, usize), Taint>;

const SINK: &str = "sink: ";
const ARGUMENT: &str = " argument ";

/// One finding per sink argument that receives a tainted value in `graph`, in block order.
pub(super) fn run(graph: &ControlFlowGraph, spec: &TaintSpec) -> Vec<TaintFinding> {
    run_reusing(graph, spec, &OnceCell::new())
}

/// Like `run`, reading the reaching definitions from `reaching`, which holds or is filled with
/// those of a graph with the blocks, edges and accesses of `graph` (its sites may differ).
pub(super) fn run_reusing(
    graph: &ControlFlowGraph,
    spec: &TaintSpec,
    reaching: &OnceCell<ReachingDefinitions>,
) -> Vec<TaintFinding> {
    if !has_source(graph, spec) || !has_sink(graph, spec) {
        return Vec::new();
    }
    let reaching = reaching.get_or_init(|| ReachingDefinitions::of(graph));
    let origins = origins::of(graph, reaching, spec);
    let mut found = Vec::new();
    for block in graph.blocks() {
        for site in &block.sites {
            found.extend(sink_findings(graph, block, site, spec, reaching, &origins));
        }
    }
    found
}

/// The taint that a return statement of `graph` gives back: the first returned value that a source
/// reaches, or the first one whose flow is proven when another one is assumed.
/// `reaching` is read as `run_reusing` reads it.
pub(super) fn returned_reusing(
    graph: &ControlFlowGraph,
    spec: &TaintSpec,
    reaching: &OnceCell<ReachingDefinitions>,
) -> Option<Taint> {
    if !has_source(graph, spec) {
        return None;
    }
    let reaching = reaching.get_or_init(|| ReachingDefinitions::of(graph));
    let origins = origins::of(graph, reaching, spec);
    let flow = Flow {
        reaching,
        origins: &origins,
        spec,
    };
    let mut best: Option<Taint> = None;
    for block in graph.blocks() {
        for node in block.nodes.iter() {
            let Some(value) = returns::value(node) else {
                continue;
            };
            let taint = taint_of(block, value, reaching, &origins, spec)
                .or_else(|| returns::split_taint(graph, block, value, &flow));
            if let Some(taint) = taint {
                let next = match best.take() {
                    Some(earlier) => Taint::better(earlier, taint),
                    None => taint,
                };
                if next.proven() {
                    return Some(next);
                }
                best = Some(next);
            }
        }
    }
    best
}

/// Whether no success value of `graph` is tainted: every tainted explicit return is an `Err(..)` and no
/// other value it may give as success is tainted.
pub(super) fn only_errors_tainted(
    graph: &ControlFlowGraph,
    spec: &TaintSpec,
    reaching: &OnceCell<ReachingDefinitions>,
) -> bool {
    let blocks = graph.blocks();
    let writes_error = blocks.iter().any(|block| {
        block.nodes.iter().filter_map(returns::value).any(|value| returns::is_error(block, value))
    });
    if !writes_error {
        return false;
    }
    let reaching = reaching.get_or_init(|| ReachingDefinitions::of(graph));
    let origins = origins::of(graph, reaching, spec);
    let flow = Flow {
        reaching,
        origins: &origins,
        spec,
    };
    let tainted = |block: &BasicBlock, value: Span| {
        taint_of(block, value, reaching, &origins, spec).is_some()
            || returns::split_taint(graph, block, value, &flow).is_some()
    };
    let clean_returns = blocks.iter().all(|block| {
        let mut values = block.nodes.iter().filter_map(returns::value);
        values.all(|value| returns::is_error(block, value) || !tainted(block, value))
    });
    let exits = blocks.iter().flat_map(|block| block.sites.iter()).filter(|site| site.name == SUCCESS_EXIT);
    clean_returns && exits.map(|site| site.span).all(|exit| blocks.iter().all(|block| !tainted(block, exit)))
}

/// The taint that reaches the argument at `argument`: a source written in it, or a tainted read.
pub(super) fn taint_of(
    block: &BasicBlock,
    argument: Span,
    reaching: &ReachingDefinitions,
    origins: &Origins,
    spec: &TaintSpec,
) -> Option<Taint> {
    GuardedArgument::plain(block, argument).taint(reaching, origins, spec)
}

fn sink_findings(
    graph: &ControlFlowGraph,
    block: &BasicBlock,
    site: &FlowSite,
    spec: &TaintSpec,
    reaching: &ReachingDefinitions,
    origins: &Origins,
) -> Vec<TaintFinding> {
    let Some(sink) = is_sink_kind(site.kind).then(|| sink_of(site, spec)).flatten() else {
        return Vec::new();
    };
    guarded_arguments(site, sink.arguments.as_slice())
        .into_iter()
        .filter(|index| *index < site.arguments.len())
        .filter_map(|index| {
            let argument = site.arguments[index];
            let guarded = GuardedArgument::of(graph, block, site, argument, sink);
            guarded
                .taint(reaching, origins, spec)
                .map(|taint| finding(site, index, taint.assuming(&sink.assumptions)))
        })
        .collect()
}

/// A call, a property write whose argument 0 is the assigned value, or a string build.
fn is_sink_kind(kind: FlowSiteKind) -> bool {
    matches!(
        kind,
        FlowSiteKind::Call | FlowSiteKind::MemberWrite | FlowSiteKind::StringBuild
    )
}

/// A string entry guards every value part of the string; other sinks guard their listed positions.
fn guarded_arguments(site: &FlowSite, listed: &[usize]) -> Vec<usize> {
    if site.kind == FlowSiteKind::StringBuild {
        (0..site.arguments.len()).collect()
    } else {
        listed.to_vec()
    }
}

fn finding(site: &FlowSite, index: usize, taint: Taint) -> TaintFinding {
    let mut path = taint.path;
    path.push(FlowStep {
        span: site.span,
        message: format!("{SINK}{}{ARGUMENT}{index}", site.name),
        file: None,
    });
    TaintFinding {
        sink: site.clone(),
        argument: index,
        source: taint.source,
        path,
        assumptions: taint.assumptions,
    }
}
