//! Which half of a `Result` the tainted values that a body gives back are in: the success value or
//! the error value. A half that is not known to be clean is tainted.

use super::analysis::{Origins, taint_of};
use super::entry::Halves;
use super::origins;
use super::returns::{self, Flow};
use super::spec::TaintSpec;
use crate::domain::flow::ReachingDefinitions;
use std::cell::OnceCell;
use ward_analysis_api::domain::ir::{
    BasicBlock, ControlFlowGraph, ERROR_VALUE, FlowSite, RESULT_TAKEN, RESULT_VALUE, SUCCESS_VALUE, Span, FlowName};

/// Which halves of the values that `graph` gives back are tainted; both when the frontend does not
/// say where they come from.
pub(super) fn of(graph: &ControlFlowGraph, spec: &TaintSpec, reaching: &OnceCell<ReachingDefinitions>) -> Halves {
    let marks: Vec<&FlowSite> = graph
        .blocks()
        .iter()
        .flat_map(|block| block.sites.iter())
        .filter(|site| site.name == RESULT_VALUE || site.name == RESULT_TAKEN)
        .collect();
    if marks.is_empty() {
        return Halves::Both;
    }
    let reaching = reaching.get_or_init(|| ReachingDefinitions::of(graph));
    let is_clean = |half: &str| {
        let marks: Vec<&FlowSite> = marks.iter().copied().filter(|mark| mark.qualifier == half).collect();
        let values: Vec<Span> = marks.iter().filter(|mark| mark.name == RESULT_VALUE).map(|mark| mark.span).collect();
        clean(&taking(graph, &marks), &values, spec, reaching)
    };
    match (is_clean(SUCCESS_VALUE), is_clean(ERROR_VALUE)) {
        (true, true) => Halves::Neither,
        (true, false) => Halves::ErrorOnly,
        (false, true) => Halves::SuccessOnly,
        (false, false) => Halves::Both,
    }
}

/// `graph` with the calls of each of `marks` taken as the half it says.
fn taking(graph: &ControlFlowGraph, marks: &[&FlowSite]) -> ControlFlowGraph {
    let mut blocks: Vec<BasicBlock> = graph.blocks().to_vec();
    for site in blocks.iter_mut().flat_map(|block| block.sites.iter_mut()) {
        let taken: Vec<&FlowName> = marks
            .iter()
            .filter(|mark| mark.span == site.span)
            .filter_map(|mark| mark.annotations.first())
            .collect();
        if !taken.is_empty() {
            site.annotations.retain(|a| a != SUCCESS_VALUE && a != ERROR_VALUE);
            site.annotations.extend(taken.into_iter().cloned());
        }
    }
    ControlFlowGraph::new(graph.body(), graph.span(), blocks, graph.entry(), graph.exit())
        .unwrap_or_else(|_| graph.clone())
}

/// Whether none of `values` is tainted.
fn clean(graph: &ControlFlowGraph, values: &[Span], spec: &TaintSpec, reaching: &ReachingDefinitions) -> bool {
    let origins: Origins = origins::of(graph, reaching, spec);
    let flow = Flow {
        reaching,
        origins: &origins,
        spec,
    };
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.sites.iter().map(move |site| (block, site.span)))
        .chain(returns::values(graph))
        .filter(|(_, span)| values.contains(span))
        .all(|(block, value)| {
            taint_of(block, value, reaching, &origins, spec)
                .or_else(|| returns::split_taint(graph, block, value, &flow))
                .is_none()
        })
}
