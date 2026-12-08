//! Taint analysis of one file: the findings of every body of the file for one specification.

use super::local::LocalMethod;
use super::shared::FileShared;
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
    run_shared(graphs, related, &FileShared::default(), spec)
}

/// Like `run`, for one file whose rules share `shared`.
#[must_use]
pub fn run_shared(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
    shared: &FileShared,
    spec: &TaintSpec,
) -> Vec<TaintFinding> {
    findings(graphs, related, shared, spec, true)
}

/// The findings of the bodies of `graphs` without the checks that a membership vouches for, as
/// `member_collections` runs them over the whole project.
pub(super) fn run_without_members(graphs: &[ControlFlowGraph], spec: &TaintSpec) -> Vec<TaintFinding> {
    findings(graphs, &[], &FileShared::default(), spec, false)
}

fn findings(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
    shared: &FileShared,
    spec: &TaintSpec,
    members: bool,
) -> Vec<TaintFinding> {
    if !may_find(graphs, related, shared, spec) {
        return Vec::new();
    }
    let (own, effective) = prepare_with(graphs, related, shared, spec, members);
    let fields = fields::of(&own, &effective);
    own.iter()
        .flat_map(|graph| analysis::run(graph, &fields::spec_for(graph, &effective, &fields)))
        .collect()
}

/// Whether the specification can report anything for the file. A finding ends at a sink, and a
/// sink is an entry of the specification or a call of a method that reaches one of its entries,
/// so a specification none of whose sinks is named anywhere in the file and the files around it
/// reports nothing, whatever it takes as sources. Likewise a finding starts at a source, and every
/// source the preparation adds (a method that returns one, a field one is stored in, a getter of a
/// bound parameter) comes from a site that a source entry names, so a specification none of whose
/// sources is named there reports nothing either.
fn may_find(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
    shared: &FileShared,
    spec: &TaintSpec,
) -> bool {
    let index = shared.sites(graphs, related);
    spec.sinks.iter().any(|entry| entry.may_occur_in(index))
        && spec.sources.iter().any(|entry| entry.may_occur_in(index))
}

/// The graphs of the file with their unfollowed calls marked, and the specification they run with.
pub(super) fn prepare(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
    declared: &TaintSpec,
) -> (Vec<ControlFlowGraph>, TaintSpec) {
    prepare_with(graphs, related, &FileShared::default(), declared, true)
}

/// Like `prepare`; `members` writes the keys that a membership or a listing vouches for clean.
fn prepare_with(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
    shared: &FileShared,
    declared: &TaintSpec,
    members: bool,
) -> (Vec<ControlFlowGraph>, TaintSpec) {
    let spec = &bound_getters::extended(declared, graphs, related);
    let reach = shared.reach(graphs, related);
    let graphs = &dispatched::apply(graphs, shared.known(graphs, related), spec);
    let called = call_keys(graphs);
    let mut methods = LocalMethod::index(graphs);
    methods.retain(|key, _| called.contains(key));
    methods.extend(reach.iter().map(|(key, method)| (key.clone(), method.clone())));
    let unfollowed = Unfollowed::of(graphs, related, &methods, spec);
    let lookups = Lookups::over(&methods, graphs, related, spec);
    let typing = typed_calls::typing(&methods);
    let checking = guarded_calls::checking(&methods);
    let marks = |graph: &ControlFlowGraph| {
        let checked = guarded_calls::apply(graph, &checking);
        let typed = typed_calls::apply(&checked, &typing);
        if members { unfollowed.apply(&lookups.apply(&typed)) } else { unfollowed.apply(&typed) }
    };
    // Every rewrite reads the methods as they were, so the marked graphs are made first and
    // swapped in afterwards, without a copy of the methods.
    let marked: Vec<ControlFlowGraph> = methods
        .values()
        .map(|method| marks(&method.graph))
        .collect();
    let own: Vec<ControlFlowGraph> = graphs
        .iter()
        .map(&marks)
        .collect();
    let methods: BTreeMap<String, LocalMethod> = methods
        .into_iter()
        .zip(marked)
        .map(|((key, mut method), graph)| {
            method.graph = graph;
            (key, method)
        })
        .collect();
    if methods.is_empty() {
        return (own, spec.clone());
    }
    let effective = summarized(spec, &methods, &own);
    (own, effective)
}

/// The methods of the related files that the file calls, directly or through each other, keyed
/// `owner#name/arity`. A name that two related files declare with one owner is left out.
pub(super) fn reachable(
    related: &[ControlFlowGraph],
    called: &BTreeSet<String>,
    own: &[ControlFlowGraph],
) -> BTreeMap<String, LocalMethod> {
    let declared = LocalMethod::index_external(related);
    // Grouped by `name/arity` once, so each called name reads its own methods, in key order,
    // instead of scanning every declared method; only a method that is reached is copied.
    let mut by_name: BTreeMap<&str, Vec<(&String, &ControlFlowGraph)>> = BTreeMap::new();
    for (key, (name_key, graph)) in &declared {
        by_name.entry(name_key.as_str()).or_default().push((key, *graph));
    }
    let mut found: BTreeMap<String, LocalMethod> = BTreeMap::new();
    let mut pending: BTreeSet<String> = called.clone();
    let mut visited: BTreeSet<String> = BTreeSet::new();
    let own_keys: BTreeSet<String> = own
        .iter()
        .filter_map(LocalMethod::signature)
        .map(|signature| signature.name_key())
        .collect();
    while let Some(name) = pending.pop_first() {
        if !visited.insert(name.clone()) {
            continue;
        }
        for &(key, graph) in by_name.get(name.as_str()).into_iter().flatten() {
            if found.contains_key(key) || own_keys.contains(key) {
                continue;
            }
            let Some(method) = LocalMethod::parse(graph) else {
                continue;
            };
            pending.extend(call_keys(std::slice::from_ref(graph)));
            found.insert(key.clone(), method.into_external(false));
        }
    }
    found
}

/// The `name/arity` of every call of the graphs.
pub(super) fn call_keys(graphs: &[ControlFlowGraph]) -> BTreeSet<String> {
    graphs
        .iter()
        .flat_map(|graph| graph.blocks().iter())
        .flat_map(|block| block.sites.iter())
        .filter(|site| site.kind == FlowSiteKind::Call)
        .map(|site| LocalMethod::key_of(&site.name, site.arguments.len()))
        .collect()
}
