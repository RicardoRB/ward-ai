//! Taint analysis of one file: the findings of every body of the file for one specification.

use super::local::LocalMethod;
use super::spec::TaintSpec;
use super::summary::summarized;
use super::unfollowed::Unfollowed;
use super::{analysis, fields};
use super::{bound_getters, guarded_calls};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{
    Confidence, ControlFlowGraph, FlowSite, FlowSiteKind, FlowStep,
};

/// A value from a source that reaches a sink argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaintFinding {
    /// The sink call.
    pub sink: FlowSite,
    /// The name of the source that produced the value.
    pub source: String,
    /// The steps from the source to the sink; the last step is the sink.
    pub path: Vec<FlowStep>,
    /// Why the flow is not proven, sorted; empty when every step was resolved.
    pub assumptions: Vec<String>,
}

impl TaintFinding {
    /// How sure the finding is: proven when the flow crosses no assumed step.
    #[must_use]
    pub fn confidence(&self) -> Confidence {
        if self.assumptions.is_empty() {
            Confidence::Proven
        } else {
            Confidence::Possible
        }
    }
}

/// The findings of the bodies of a file.
#[must_use]
pub fn run(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
    spec: &TaintSpec,
) -> Vec<TaintFinding> {
    let (own, effective) = prepare(graphs, related, spec);
    let fields = fields::of(&own, &effective);
    own.iter()
        .flat_map(|graph| analysis::run(graph, &fields::spec_for(graph, &effective, &fields)))
        .collect()
}

/// The graphs of the file with their unfollowed calls marked, and the specification they run with.
pub(super) fn prepare(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
    declared: &TaintSpec,
) -> (Vec<ControlFlowGraph>, TaintSpec) {
    let spec = &bound_getters::extend(declared, &bound_getters::types_of(graphs, related));
    let called = call_keys(graphs);
    let mut methods = LocalMethod::index(graphs);
    methods.retain(|key, _| called.contains(key));
    let unfollowed = Unfollowed::of(graphs, &methods, spec);
    let checked = methods.clone();
    let guards = |graph: &ControlFlowGraph| guarded_calls::apply(graph, &checked);
    let methods: BTreeMap<String, LocalMethod> = methods
        .into_iter()
        .map(|(key, method)| {
            let marked = unfollowed.apply(&guards(&method.graph));
            (key, method.with_graph(marked))
        })
        .collect();
    let own: Vec<ControlFlowGraph> = graphs
        .iter()
        .map(|graph| unfollowed.apply(&guards(graph)))
        .collect();
    if methods.is_empty() {
        return (own, spec.clone());
    }
    let effective = summarized(spec, &methods, &own);
    (own, effective)
}

/// The `name/arity` of every call of the graphs.
fn call_keys(graphs: &[ControlFlowGraph]) -> BTreeSet<String> {
    graphs
        .iter()
        .flat_map(|graph| graph.blocks().iter())
        .flat_map(|block| block.sites.iter())
        .filter(|site| site.kind == FlowSiteKind::Call)
        .map(|site| LocalMethod::key_of(&site.name, site.arguments.len()))
        .collect()
}
