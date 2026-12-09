//! Taint analysis of one file: the findings of every body of the file for one specification.

use super::local::LocalMethod;
use super::shared::{ExternalIndex, FileShared};
use super::member_lookups::Lookups;
use super::spec::TaintSpec;
use super::summary::{ProjectSummaries, summarized};
use super::unfollowed::{Declared, Unfollowed};
use super::{analysis, fields};
use super::{bound_getters, dispatched, guarded_calls, typed_calls};
use crate::domain::flow::RelatedGraphs;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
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
    findings(graphs, &RelatedGraphs::new(related.to_vec()), &FileShared::default(), None, spec, true)
}

/// Like `run`, for one file whose rules share `shared`. With `project`, the methods of related
/// files take the summaries the project gives them (see `ProjectSummaries`) instead of the ones
/// this file would compute.
#[must_use]
pub fn run_shared(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    spec: &TaintSpec,
) -> Vec<TaintFinding> {
    findings(graphs, &RelatedGraphs::new(related.to_vec()), shared, project, spec, true)
}

/// Like `run_shared`, for the graphs around a file as the engine gives them, shared with the other
/// files of its dependency component.
#[must_use]
pub fn run_viewed(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    spec: &TaintSpec,
) -> Vec<TaintFinding> {
    findings(graphs, related, shared, project, spec, true)
}

/// The findings of the bodies of `graphs` without the checks that a membership vouches for, as
/// `member_collections` runs them over the whole project.
pub(super) fn run_without_members(graphs: &[ControlFlowGraph], spec: &TaintSpec) -> Vec<TaintFinding> {
    findings(graphs, &RelatedGraphs::default(), &FileShared::default(), None, spec, false)
}

fn findings(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    spec: &TaintSpec,
    members: bool,
) -> Vec<TaintFinding> {
    if !may_find(graphs, related, shared, spec) {
        return Vec::new();
    }
    let (own, effective) = prepare_with(graphs, related, shared, project, spec, members);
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
    related: &RelatedGraphs,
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
    prepare_with(graphs, &RelatedGraphs::new(related.to_vec()), &FileShared::default(), None, declared, true)
}

/// Like `prepare`; `members` writes the keys that a membership or a listing vouches for clean.
fn prepare_with(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    declared: &TaintSpec,
    members: bool,
) -> (Vec<ControlFlowGraph>, TaintSpec) {
    let spec = &bound_getters::extended(declared, || shared.bound(graphs, related));
    let reach = shared.reach(graphs, related);
    let graphs = &dispatched::apply(graphs, shared.known(graphs, related), spec);
    let called = call_keys(graphs);
    let mut methods = LocalMethod::index(graphs);
    methods.retain(|key, _| called.contains(key));
    methods.extend(reach.iter().map(|(key, method)| (key.clone(), method.clone())));
    // the methods whose summary the project gives are read, never analysed, so not marked
    let analysed = |key: &str, method: &LocalMethod| project.is_none_or(|project| !project.knows(key, method));
    let (own, methods) = marked(graphs, related, shared.declared(graphs, related), methods, spec, members, analysed);
    if methods.is_empty() {
        return (own, spec.clone());
    }
    let effective = summarized(spec, &methods, &own, project);
    (own, effective)
}

/// The summaries of every method of `graphs` that a call reaches, all of them taken as methods of
/// related files with no file of their own around them, for the project-wide summaries of `declared`.
pub(super) fn project_summaries(graphs: &[ControlFlowGraph], declared: &TaintSpec) -> BTreeMap<String, (LocalMethod, Option<super::summary::MethodSummary>)> {
    let bound = bound_getters::types_of(graphs.iter());
    let spec = &bound_getters::extended(declared, || &bound);
    let methods = reach_through(&ExternalIndex::of(graphs.iter()), |at| &graphs[at], &(0..0), &call_keys(graphs), &[]);
    let related = RelatedGraphs::new(graphs.to_vec());
    let (_, methods) = marked(&[], &related, &Declared::of(graphs.iter()), methods, spec, true, |_, _| true);
    let summaries = super::summary::computed(spec, &methods, None);
    methods
        .into_iter()
        .map(|(key, method)| {
            let summary = summaries.get(&key).cloned();
            (key, (method, summary))
        })
        .collect()
}

/// The graphs of the file and the methods that `analysed` names with their calls marked: guarded
/// and typed calls, member lookups (with `members`) and unfollowed calls.
fn marked(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    declared: &Declared,
    methods: BTreeMap<String, LocalMethod>,
    spec: &TaintSpec,
    members: bool,
    analysed: impl Fn(&str, &LocalMethod) -> bool,
) -> (Vec<ControlFlowGraph>, BTreeMap<String, LocalMethod>) {
    let unfollowed = Unfollowed::of(declared, &methods, spec);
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
    let marked: Vec<Option<ControlFlowGraph>> = methods
        .iter()
        .map(|(key, method)| analysed(key, method).then(|| marks(&method.graph)))
        .collect();
    let own: Vec<ControlFlowGraph> = graphs
        .iter()
        .map(&marks)
        .collect();
    drop(lookups);
    drop(unfollowed);
    let methods: BTreeMap<String, LocalMethod> = methods
        .into_iter()
        .zip(marked)
        .map(|((key, mut method), graph)| {
            if let Some(graph) = graph {
                method.graph = graph;
            }
            (key, method)
        })
        .collect();
    (own, methods)
}

/// The methods of the related files that the file calls, directly or through each other, keyed
/// `owner#name/arity`: the graphs that `index` places, read through `graph_at`, except those at
/// `skipped`, the file's own. A name that two of those graphs declare with one owner is left out.
pub(super) fn reach_through<'g>(
    index: &ExternalIndex,
    graph_at: impl Fn(usize) -> &'g ControlFlowGraph,
    skipped: &Range<usize>,
    called: &BTreeSet<String>,
    own: &[ControlFlowGraph],
) -> BTreeMap<String, LocalMethod> {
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
        for key in index.named(&name) {
            if found.contains_key(key) || own_keys.contains(key) {
                continue;
            }
            let Some(graph) = index.unique(key, skipped).map(&graph_at) else {
                continue;
            };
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
