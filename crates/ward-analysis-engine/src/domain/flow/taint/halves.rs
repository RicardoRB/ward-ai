//! Which half of a `Result` the tainted values that a body gives back are in: the success value or
//! the error value. A half that is not known to be clean is tainted.

use super::analysis::{Origins, taint_of};
use super::entry::Halves;
use super::origins;
use super::returns::{self, Flow};
use super::spans::contains;
use super::spec::TaintSpec;
use crate::domain::flow::ReachingDefinitions;
use std::cell::OnceCell;
use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, ERROR_VALUE, SUCCESS_VALUE, Span};

/// Which halves of the values that `graph` gives back are tainted.
pub(super) fn of(graph: &ControlFlowGraph, spec: &TaintSpec, reaching: &OnceCell<ReachingDefinitions>) -> Halves {
    let reaching = reaching.get_or_init(|| ReachingDefinitions::of(graph));
    let values: Vec<Span> = returns::values(graph)
        .filter(|(block, value)| !returns::is_written(block, *value, returns::ERR))
        .map(|(_, value)| value)
        .collect();
    let error_only = clean(&taking(graph, &values, &[], SUCCESS_VALUE), &values, spec, reaching);
    let mut values: Vec<Span> = returns::values(graph)
        .filter(|(block, value)| !returns::is_written(block, *value, returns::OK))
        .map(|(_, value)| value)
        .collect();
    let propagated: Vec<Span> = returns::propagated(graph).collect();
    let taken = taking(graph, &values, &propagated, ERROR_VALUE);
    values.extend(&propagated);
    match (error_only, clean(&taken, &values, spec, reaching)) {
        (true, false) => Halves::ErrorOnly,
        (false, true) => Halves::SuccessOnly,
        _ => Halves::Both,
    }
}

/// `graph` with the calls that are one of `values` or `propagated` taken as the half `half`. A
/// propagated value passes on its error even where its own calls are taken as success values.
fn taking(graph: &ControlFlowGraph, values: &[Span], propagated: &[Span], half: &str) -> ControlFlowGraph {
    let mut blocks: Vec<BasicBlock> = graph.blocks().to_vec();
    for site in blocks.iter_mut().flat_map(|block| block.sites.iter_mut()) {
        if propagated.iter().any(|value| contains(*value, site.span)) {
            site.annotations.retain(|a| a != SUCCESS_VALUE);
        }
        if values.contains(&site.span) || propagated.contains(&site.span) {
            site.annotations.push(half.to_owned());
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
