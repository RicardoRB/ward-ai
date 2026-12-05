//! Taint analysis of one file: the findings of every body of the file for one specification.

use super::local::LocalMethod;
use super::member_lookups::Lookups;
use super::spec::TaintSpec;
use super::summary::summarized;
use super::unfollowed::Unfollowed;
use super::{analysis, fields};
use super::{bound_getters, dispatched, guarded_calls, typed_calls};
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
    findings(graphs, related, spec, true)
}

/// The findings of the bodies of `graphs` without the checks that a membership vouches for, as
/// `member_collections` runs them over the whole project.
pub(super) fn run_without_members(graphs: &[ControlFlowGraph], spec: &TaintSpec) -> Vec<TaintFinding> {
    findings(graphs, &[], spec, false)
}

fn findings(graphs: &[ControlFlowGraph], related: &[ControlFlowGraph], spec: &TaintSpec, members: bool) -> Vec<TaintFinding> {
    let (own, effective) = prepare_with(graphs, related, spec, members);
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
    prepare_with(graphs, related, declared, true)
}

/// Like `prepare`; `members` writes the keys that a membership or a listing vouches for clean.
fn prepare_with(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
    declared: &TaintSpec,
    members: bool,
) -> (Vec<ControlFlowGraph>, TaintSpec) {
    let spec = &bound_getters::extend(declared, &bound_getters::types_of(graphs, related));
    let graphs = &dispatched::apply(graphs, related, spec);
    let called = call_keys(graphs);
    let mut methods = LocalMethod::index(graphs);
    methods.retain(|key, _| called.contains(key));
    methods.extend(reachable(related, &called, graphs));
    let unfollowed = Unfollowed::of(graphs, related, &methods, spec);
    let checked = methods.clone();
    let lookups = Lookups::over(&checked, graphs, related, spec);
    let typing = typed_calls::typing(&checked);
    let guards = |graph: &ControlFlowGraph| {
        let typed = typed_calls::apply(&guarded_calls::apply(graph, &checked), &typing);
        if members { lookups.apply(&typed) } else { typed }
    };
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

/// The methods of the related files that the file calls, directly or through each other, keyed
/// `owner#name/arity`. A name that two related files declare with one owner is left out.
fn reachable(
    related: &[ControlFlowGraph],
    called: &BTreeSet<String>,
    own: &[ControlFlowGraph],
) -> BTreeMap<String, LocalMethod> {
    let declared = LocalMethod::index_external(related);
    let mut found: BTreeMap<String, LocalMethod> = BTreeMap::new();
    let mut pending: BTreeSet<String> = called.clone();
    let mut visited: BTreeSet<String> = BTreeSet::new();
    let own_keys: BTreeSet<String> = own
        .iter()
        .filter_map(LocalMethod::parse)
        .map(|method| method.key())
        .collect();
    while let Some(name) = pending.pop_first() {
        if !visited.insert(name.clone()) {
            continue;
        }
        for (key, method) in declared
            .iter()
            .filter(|(_, method)| method.name_key() == name)
        {
            if found.contains_key(key) || own_keys.contains(key) {
                continue;
            }
            pending.extend(call_keys(std::slice::from_ref(&method.graph)));
            found.insert(key.clone(), method.clone());
        }
    }
    found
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
