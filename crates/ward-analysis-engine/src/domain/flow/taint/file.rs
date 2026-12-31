//! Taint analysis of one file: the findings of every body of the file for one specification.

use super::own_calls;
use super::callers::{self, Callers};
use super::fields::Fields;
use super::local::LocalMethod;
use super::member_lookup;
#[cfg(any(test, feature = "verify-shared"))]
use super::shared::ExternalIndex;
use super::shared::{Externals, FileShared, Reached, Reused};
use super::member_lookups::Lookups;
use super::spec::{Entries, TaintSpec};
use super::catalog::{GraphCatalog, Quick};
use super::summary::{MethodBody, MethodSummary, ProjectSummaries, summarized, summarized_shared};
#[cfg(any(test, feature = "verify-shared"))]
use super::summary::{History, Rounds, Users, computed_after, computed_project, derived, derived_base};
use super::overlay::DerivedBase;
use super::unfollowed::{Declared, Unfollowed};
use super::{analysis, fields};
use super::{bound_getters, dispatched, guarded_calls, typed_calls};
use crate::domain::flow::RelatedGraphs;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet, BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;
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
    /// The position of the sink argument that holds the value.
    pub argument: usize,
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

    /// Whether the sink call is one that `declared` lists, not a call to a method of the project
    /// that passes its argument, or a part of it, on to one.
    #[must_use]
    pub fn is_at_sink_of(&self, declared: &TaintSpec) -> bool {
        declared.matching(Entries::Sinks, &self.sink).any(|entry| self.sink.kind == FlowSiteKind::StringBuild || entry.arguments.contains(&self.argument))
    }
}

/// The findings of the bodies of a file.
#[must_use]
pub fn run(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
    spec: &TaintSpec,
) -> Vec<TaintFinding> {
    findings(graphs, &RelatedGraphs::new(related.to_vec()), &FileShared::default(), None, spec, Keeping::ALL)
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
    findings(graphs, &RelatedGraphs::new(related.to_vec()), shared, project, spec, Keeping::ALL)
}

/// Which findings a run of a file's rule keeps.
#[derive(Clone, Copy)]
pub(super) struct Keeping<'a> {
    /// Whether the checks that a membership vouches for count.
    pub(super) members: bool,
    /// Whether a finding can be reported; one that cannot hides no other finding of its line.
    pub(super) reportable: &'a dyn Fn(&TaintFinding) -> bool,
}

impl Keeping<'_> {
    pub(super) const ALL: Keeping<'static> = Keeping { members: true, reportable: &|_| true };
}

/// Like `run_shared`, for the graphs around a file as the engine gives them, shared with the other
/// files of its dependency component. Only the findings that `reportable` accepts are given.
#[must_use]
pub fn run_viewed(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    spec: &TaintSpec,
    reportable: &dyn Fn(&TaintFinding) -> bool,
) -> Vec<TaintFinding> {
    let keeping = Keeping { members: true, reportable };
    let found = findings(graphs, related, shared, project, spec, keeping);
    #[cfg(any(test, feature = "verify-shared"))]
    verify_slim((graphs, related, shared), project, spec, (keeping, &found));
    found
}

/// Verify mode (#1395): panics, naming the file, when the slim graphs `related` give other findings
/// than the graphs with all their nodes. With `project`, a related method takes its summary; without
/// it, every summary is computed from the related graphs.
#[cfg(any(test, feature = "verify-shared"))]
fn verify_slim(
    (graphs, related, shared): (&[ControlFlowGraph], &RelatedGraphs, &FileShared),
    project: Option<&ProjectSummaries>,
    spec: &TaintSpec,
    (keeping, found): (Keeping<'_>, &[TaintFinding]),
) {
    let Some((path, full)) = shared.full_related() else {
        return;
    };
    let slim = shared.alone(graphs, related);
    let alone = |(related, shared): (&RelatedGraphs, &FileShared), project| findings(graphs, related, shared, project, spec, keeping);
    assert!(
        found == alone(full.parts(), project) && alone(slim.parts(), None) == alone(full.parts(), None),
        "the slim related graphs of {path} give other findings than the full ones"
    );
}

/// The findings of the bodies of `graphs` without the checks that a membership vouches for, as
/// `member_collections` runs them over the whole project.
pub(super) fn run_without_members(graphs: &[ControlFlowGraph], spec: &TaintSpec) -> Vec<TaintFinding> {
    findings(graphs, &RelatedGraphs::default(), &FileShared::default(), None, spec, Keeping { members: false, ..Keeping::ALL })
}

fn findings(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    spec: &TaintSpec,
    keeping: Keeping<'_>,
) -> Vec<TaintFinding> {
    if project.is_some_and(|project| !project.may_find_in(graphs, shared.own_sites(graphs), spec)) {
        #[cfg(any(test, feature = "verify-shared"))]
        assert!(
            found_in(graphs, related, shared, project, spec, keeping).is_empty(),
            "a file whose own sites admit no finding has one"
        );
        return Vec::new();
    }
    let near = project.and_then(|project| shared.near(graphs, related, project));
    let found = found_with(graphs, related, shared, project, spec, keeping, near);
    #[cfg(any(test, feature = "verify-shared"))]
    if near.is_some() {
        assert_eq!(
            found,
            found_in(graphs, related, shared, project, spec, keeping),
            "the methods near a file give it other findings than every method it reaches"
        );
    }
    found
}

/// The findings of a file whose own sites may have one, reading every method it reaches.
#[cfg(any(test, feature = "verify-shared"))]
fn found_in(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    spec: &TaintSpec,
    keeping: Keeping<'_>,
) -> Vec<TaintFinding> {
    found_with(graphs, related, shared, project, spec, keeping, None)
}

/// The findings of a file, reading the methods of `near`, or without it every method it reaches.
fn found_with(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    spec: &TaintSpec,
    keeping: Keeping<'_>,
    near: Option<Reached<'_>>,
) -> Vec<TaintFinding> {
    let flowing = project.filter(|project| project.follows_flows());
    if !may_find(graphs, related, shared, spec, flowing) {
        return Vec::new();
    }
    let Some(near) = near else {
        return found_from(graphs, spec, flowing, prepare_with(graphs, related, shared, project, spec, keeping.members), keeping.reportable);
    };
    let from = |reached| found_from(graphs, spec, flowing, prepare_from(graphs, related, shared, project, spec, keeping.members, reached), keeping.reportable);
    if from(Reached { cleaning: false, ..near }).is_empty() { Vec::new() } else { from(near) }
}

/// The findings of the graphs of a file with the preparation of a rule.
fn found_from(graphs: &[ControlFlowGraph], spec: &TaintSpec, flowing: Option<&ProjectSummaries>, prepared: Prepared, reportable: &dyn Fn(&TaintFinding) -> bool) -> Vec<TaintFinding> {
    let Prepared { own, spec: effective, fields } = prepared;
    let run_spec = match flowing {
        Some(_) if !fields.is_empty() => Cow::Owned(fields::with_statics(&effective, &fields)),
        _ => Cow::Borrowed(&effective),
    };
    let mut found: Vec<TaintFinding> = own
        .iter()
        .flat_map(|graph| analysis::run(graph, &fields::spec_for(graph, &run_spec, &fields)))
        .filter(|finding| reportable(finding))
        .collect();
    if let Some(project) = flowing {
        let mut reported: BTreeSet<usize> = found.iter().map(|finding| finding.sink.span.start_line()).collect();
        found.extend(callers::findings(graphs, &own, spec, &run_spec, &fields, project, callers::Reporting { reported: &mut reported, reportable }));
    }
    found
}

/// Whether the specification can report anything for the file. A finding ends at a sink, and a
/// sink is an entry of the specification or a call of a method that reaches one of its entries,
/// so a specification none of whose sinks is named anywhere in the file and the files around it
/// reports nothing, whatever it takes as sources. Likewise a finding starts at a source, and every
/// source the preparation adds (a method that returns one, a field one is stored in, a getter of a
/// bound parameter) comes from a site that a source entry names, so a specification none of whose
/// sources is named there reports nothing either. A project that follows flows (see
/// `ProjectSummaries::following`) also gives a source to a read of a field that another class
/// stores one into, to a getter of such a field and to a method that callers pass one to.
fn may_find(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    spec: &TaintSpec,
    flowing: Option<&ProjectSummaries>,
) -> bool {
    let index = shared.sites(graphs, related);
    spec.sinks.iter().any(|entry| entry.may_occur_in(index))
        && (spec.sources.iter().any(|entry| entry.may_occur_in(index)) || flowing.is_some_and(|project| project.feeds(graphs, index)))
}

/// What the preparation of one rule gives: the graphs of the file with their unfollowed calls
/// marked, the specification they run with and the fields that the project's classes store
/// tainted values into (which the file's own classes read as sources).
pub(super) struct Prepared {
    pub(super) own: Vec<ControlFlowGraph>,
    pub(super) spec: TaintSpec,
    pub(super) fields: Fields,
}

/// The graphs of the file with their unfollowed calls marked, and the specification they run with.
pub(super) fn prepare(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
    declared: &TaintSpec,
) -> (Vec<ControlFlowGraph>, TaintSpec) {
    let prepared = prepare_with(graphs, &RelatedGraphs::new(related.to_vec()), &FileShared::default(), None, declared, true);
    (prepared.own, prepared.spec)
}

/// Like `prepare`; `members` writes the keys that a membership or a listing vouches for clean.
fn prepare_with(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    declared: &TaintSpec,
    members: bool,
) -> Prepared {
    let prepared = prepare_shared(graphs, related, shared, project, declared, members);
    #[cfg(any(test, feature = "verify-shared"))]
    verify_preparation(graphs, related, shared, project, declared, members, &prepared);
    prepared
}

/// The preparation of one rule, reading what no specification changes from `shared`.
fn prepare_shared(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    declared: &TaintSpec,
    members: bool,
) -> Prepared {
    prepare_from(graphs, related, shared, project, declared, members, shared.reached(graphs, related))
}

/// The preparation of one rule that reads the methods of `reached`.
fn prepare_from(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    declared: &TaintSpec,
    members: bool,
    reached: Reached<'_>,
) -> Prepared {
    let spec = &bound_getters::extended(declared, || shared.bound(graphs, related));
    let unnamed = graphs;
    let (graphs, methods) = called_methods(graphs, related, shared, spec, reached.methods);
    let graphs = &graphs;
    let reused = Reused::new(reached, &methods);
    let reading = Reading::File { reused: &reused, project };
    let (own, methods) = marked(graphs, related, shared.declared(graphs, related), methods, spec, members, &reading);
    let effective = if methods.is_empty() {
        spec.clone()
    } else {
        match project {
            Some(project) => summarized_shared(spec, &methods, &own, project, Some(&reused)),
            None => summarized(spec, &methods, &own, None, Some(&reused), &Fields::new()),
        }
    };
    followed(own, &methods, &|| shared.reach(unnamed, related), spec, effective, project, Some(&reused))
}

/// The graphs with their dispatched calls resolved, and the methods they call: those defined in
/// the graphs themselves and those of `reach`, in related files.
fn called_methods(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    spec: &TaintSpec,
    reach: &BTreeMap<String, LocalMethod>,
) -> (Vec<ControlFlowGraph>, BTreeMap<String, LocalMethod>) {
    let declared = shared.declared(graphs, related);
    let own: Vec<ControlFlowGraph> = graphs.iter().map(|graph| own_calls::apply(graph, declared)).collect();
    let graphs = dispatched::apply(&own, shared.known(graphs, related), spec);
    let called = call_keys(&graphs);
    let mut methods = LocalMethod::index(&graphs);
    methods.retain(|_, method| called.contains(&method.name_key()));
    methods.extend(reach.iter().map(|(key, method)| (key.clone(), method.clone())));
    (graphs, methods)
}

/// The preparation with the fields that the file's classes store tainted values into. A project
/// that follows flows lets a method that reads such a field (a getter) return a tainted value, so
/// the summaries are made again once the fields are known. `reach` gives every method the file
/// reaches, of which `methods` may hold only the near ones.
fn followed<'r>(
    own: Vec<ControlFlowGraph>,
    methods: &BTreeMap<String, LocalMethod>,
    reach: &dyn Fn() -> &'r BTreeMap<String, LocalMethod>,
    spec: &TaintSpec,
    mut effective: TaintSpec,
    project: Option<&ProjectSummaries>,
    reused: Option<&Reused<'_>>,
) -> Prepared {
    let flowing = project.filter(|project| project.follows_flows());
    let known = flowing.map(|project| project.fields.clone()).unwrap_or_default();
    let mut fields = fields::seeded(&own, &effective, known, flowing.is_some());
    let reads = |method: &LocalMethod| fields::method_reads_tainted(method, &fields);
    if flowing.is_some() && (methods.values().any(reads) || reach().values().any(reads)) {
        effective = summarized(spec, methods, &own, project, reused, &fields);
        fields = fields::seeded(&own, &effective, fields, true);
    }
    Prepared { own, spec: effective, fields }
}

/// Verify mode: the preparation of `prepare_with` again, for the file alone and with nothing read
/// from the facts of its reached methods; panics when it differs from `prepared`.
#[cfg(any(test, feature = "verify-shared"))]
fn verify_preparation(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    declared: &TaintSpec,
    members: bool,
    prepared: &Prepared,
) {
    let alone = prepare_alone(graphs, related, shared, project, declared, members);
    assert!(
        alone.own == prepared.own && alone.spec.dump() == prepared.spec.dump() && alone.fields == prepared.fields,
        "shared taint part `reached method facts` changed the preparation of a file for one rule"
    );
}

/// The preparation of `prepare_with` with every part built for the file alone (see
/// `FileShared::alone`, which keeps them for the rules of `shared`) and nothing read from the facts
/// of its reached methods.
#[cfg(any(test, feature = "verify-shared"))]
fn prepare_alone(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    project: Option<&ProjectSummaries>,
    declared: &TaintSpec,
    members: bool,
) -> Prepared {
    let alone = shared.alone(graphs, related);
    let (related, shared) = alone.parts();
    let spec = &bound_getters::extended(declared, || shared.bound(graphs, related));
    let (graphs, methods) = called_methods(graphs, related, shared, spec, shared.reach(graphs, related));
    let graphs = &graphs;
    let facts = super::shared::ReachFacts::default();
    let reused = Reused { facts: &facts, at: vec![None; methods.len()], cleaning: true };
    let reading = Reading::File { reused: &reused, project };
    let (own, methods) = marked(graphs, related, shared.declared(graphs, related), methods, spec, members, &reading);
    let effective = if methods.is_empty() {
        spec.clone()
    } else {
        summarized(spec, &methods, &own, project, Some(&reused), &Fields::new())
    };
    followed(own, &methods, &|| shared.reach(graphs, related), spec, effective, project, Some(&reused))
}

/// What the project knows of its methods: the summary of each, and with `flows` the fields that
/// its classes store tainted values into and what callers pass to each method.
pub(super) struct ProjectAnalysis {
    /// Where the body of each method is, by key.
    pub(super) bodies: Arc<HashMap<String, MethodBody>>,
    pub(super) summaries: BTreeMap<String, MethodSummary>,
    /// The entries that the summaries give.
    pub(super) derived: Arc<DerivedBase>,
    pub(super) fields: Fields,
    /// The names of the methods that read a field that is tainted in their class.
    pub(super) readers: BTreeSet<String>,
    pub(super) callers: Callers,
    /// The names of the methods whose key two or more graphs declare.
    pub(super) ambiguous: HashSet<String>,
}

/// Verify mode: the summaries of every method of `graphs` that a call reaches, all of them taken as
/// methods of related files with no file of their own around them, for the project-wide summaries
/// of `declared`, with nothing shared with another specification (see `project_rule`, which gives
/// the same from the shared pass). With `flows` every graph is marked as well, for the fields and
/// callers (see `callers`).
#[cfg(any(test, feature = "verify-shared"))]
pub(super) fn project_summaries(graphs: &[ControlFlowGraph], declared: &TaintSpec, flows: bool) -> ProjectAnalysis {
    let bound = bound_getters::types_of(graphs.iter());
    let spec = &bound_getters::extended(declared, || &bound);
    let index = ExternalIndex::of(graphs.iter(), None);
    let ambiguous = index.ambiguous().map(str::to_owned).collect();
    let methods = by_key(reach_through(&index, |at| &graphs[at], &(0..0), call_keys(graphs), &[], None));
    let related = RelatedGraphs::new(graphs.to_vec());
    let every: &[ControlFlowGraph] = if flows { graphs } else { &[] };
    let (own, methods) = marked(every, &related, &Declared::of(graphs.iter(), None), methods, spec, true, &Reading::Project);
    let rounds = Rounds::picking(&methods, None, |_| true);
    let mut history = History::new();
    let mut summaries = computed_project(spec, &rounds, None, Some(&mut history));
    let mut fields = Fields::new();
    let mut callers = Callers::new();
    let mut readers = BTreeSet::new();
    if flows {
        fields = fields::seeded(&own, &derived(spec, &methods, &summaries), Fields::new(), true);
        if methods.values().any(|method| fields::method_reads_tainted(method, &fields)) {
            summaries = computed_after(spec, &rounds, &Users::of(&rounds), &fields, &history);
            assert!(
                summaries == super::summary::computed(spec, &methods, None, None, &fields),
                "the summaries that start from the rounds without fields differ from those made again"
            );
            fields = fields::seeded(&own, &derived(spec, &methods, &summaries), fields, true);
        }
        readers = methods.values().filter(|method| fields::method_reads_tainted(method, &fields)).map(|method| method.name.clone()).collect();
        let effective = derived(spec, &methods, &summaries);
        let run_spec = if fields.is_empty() { effective } else { let widened = fields::with_statics(&effective, &fields); drop(effective); widened };
        let own: Vec<&ControlFlowGraph> = own.iter().collect();
        callers = callers::of(own.iter().map(|graph| Cow::Borrowed(*graph)), &methods, &BTreeMap::new(), &summaries, &run_spec, &fields);
    }
    let derived = Arc::new(derived_base(&methods, &summaries));
    ProjectAnalysis { bodies: MethodBody::of_all(&methods), summaries, derived, fields, readers, callers, ambiguous }
}

/// The graphs of the file and the methods that `analysed` names with their calls marked (see
/// `Marker`).
pub(super) fn marked(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    declared: &Declared,
    methods: BTreeMap<String, LocalMethod>,
    spec: &TaintSpec,
    members: bool,
    reading: &Reading<'_>,
) -> (Vec<ControlFlowGraph>, BTreeMap<String, LocalMethod>) {
    let reused = reading.reused();
    let unfollowed = Unfollowed::of(declared, &methods, spec, reused);
    let marker = Marker::new(unfollowed, &methods, reused, members.then(|| Lookups::over(&methods, graphs, related, spec)));
    // Every rewrite reads the methods as they were, so the marked graphs are made first and
    // swapped in afterwards, without a copy of the methods.
    let marked: Vec<Option<ControlFlowGraph>> = methods
        .iter()
        .map(|(key, method)| reading.analysed(key, method).then(|| marker.mark(&method.graph)))
        .collect();
    let own: Vec<ControlFlowGraph> = graphs.iter().map(|graph| marker.mark(graph)).collect();
    drop(marker);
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

/// What marks the calls of a graph: guarded and typed calls, member lookups (when it has them) and
/// unfollowed calls, read from the methods around it.
pub(super) struct Marker<'a> {
    unfollowed: Unfollowed<'a>,
    lookups: Option<Lookups<'a>>,
    typing: Vec<typed_calls::Typing<'a>>,
    checking: Vec<guarded_calls::Checking<'a>>,
}

impl<'a> Marker<'a> {
    pub(super) fn new(unfollowed: Unfollowed<'a>, methods: &'a BTreeMap<String, LocalMethod>, reused: Option<&'a Reused<'a>>, lookups: Option<Lookups<'a>>) -> Self {
        Self { unfollowed, lookups, typing: typed_calls::typing(methods, reused), checking: guarded_calls::checking(methods, reused) }
    }

    pub(super) fn mark(&self, graph: &ControlFlowGraph) -> ControlFlowGraph {
        let own = self.unfollowed.marked_own(graph);
        let checked = guarded_calls::apply(&own, &self.checking);
        let typed = typed_calls::apply(&checked, &self.typing);
        match &self.lookups {
            Some(lookups) => self.unfollowed.apply(&lookups.apply(&typed)),
            None => self.unfollowed.apply(&typed),
        }
    }
}

/// How `marked` reads the methods: for the project, every method is analysed and nothing is
/// reused; for a file, the reached methods' facts come from `reused`, and a method whose summary
/// the project gives is read, never analysed, so not marked.
pub(super) enum Reading<'r> {
    Project,
    File { reused: &'r Reused<'r>, project: Option<&'r ProjectSummaries> },
}

impl Reading<'_> {
    fn reused(&self) -> Option<&Reused<'_>> {
        match self {
            Self::Project => None,
            Self::File { reused, .. } => Some(reused),
        }
    }

    fn analysed(&self, key: &str, method: &LocalMethod) -> bool {
        match self {
            Self::Project | Self::File { project: None, .. } => true,
            Self::File { project: Some(project), .. } => !project.knows(key, method),
        }
    }
}

/// The methods of the related files that the file calls, directly or through each other, keyed
/// `owner#name/arity`: the graphs that `index` places, read through `graph_at`, except those at
/// `skipped`, the file's own. A name that two of those graphs declare with one owner is left out.
/// The methods are borrowed from the catalog, since a file reaches many more than it reads.
pub(super) fn reach_through<'g>(
    index: &'g dyn Externals,
    graph_at: impl Fn(usize) -> &'g ControlFlowGraph,
    skipped: &Range<usize>,
    called: BTreeSet<String>,
    own: &[ControlFlowGraph],
    catalog: Option<&'g GraphCatalog>,
) -> Vec<(&'g str, Cow<'g, LocalMethod>)> {
    let mut found = Vec::new();
    let mut pending: Vec<Cow<'g, str>> = called.into_iter().map(Cow::Owned).collect();
    let mut visited: HashSet<Cow<'g, str>, Quick> = HashSet::default();
    let own_keys: BTreeSet<String> = own
        .iter()
        .filter_map(LocalMethod::signature)
        .map(|signature| signature.name_key())
        .collect();
    while let Some(name) = pending.pop() {
        if visited.contains(&name) {
            continue;
        }
        // a key has one name, so each is read once
        for key in index.named(&name).iter().filter(|key| !own_keys.contains(&***key)) {
            let Some(graph) = index.unique(key, skipped).map(&graph_at) else {
                continue;
            };
            let held = catalog.and_then(|catalog| catalog.get(graph));
            let method = match held {
                Some(held) => held.method.as_deref().map(Cow::Borrowed),
                None => LocalMethod::parse(graph).map(|method| Cow::Owned(method.into_external(false))),
            };
            let Some(method) = method else {
                continue;
            };
            match held {
                Some(held) => pending.extend(held.calls.iter().map(|call| Cow::Borrowed(&**call))),
                None => pending.extend(call_keys(std::slice::from_ref(graph)).into_iter().map(Cow::Owned)),
            }
            found.push((&**key, method));
        }
        visited.insert(name);
    }
    found
}

/// The reached methods by key, as copies.
pub(super) fn by_key(found: Vec<(&str, Cow<'_, LocalMethod>)>) -> BTreeMap<String, LocalMethod> {
    found.into_iter().map(|(key, method)| (key.to_owned(), method.into_owned())).collect()
}

/// The `name/arity` of every call of the graphs; a call that may be of an extension method also has
/// the arity that passes its receiver.
pub(super) fn call_keys(graphs: &[ControlFlowGraph]) -> BTreeSet<String> {
    graphs
        .iter()
        .flat_map(|graph| graph.blocks().iter())
        .flat_map(|block| block.sites.iter())
        .filter(|site| site.kind == FlowSiteKind::Call)
        .flat_map(|site| {
            let extended = site.annotations.iter().any(|note| note.starts_with(member_lookup::RECEIVER)).then(|| LocalMethod::key_of(&site.name, site.arguments.len() + 1));
            [Some(LocalMethod::key_of(&site.name, site.arguments.len())), extended].into_iter().flatten()
        })
        .collect()
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::entry::TaintEntry;
    use super::*;
    use ward_analysis_api::domain::ir::{AccessKind, BasicBlock, Span, VariableAccess};

    fn site(kind: FlowSiteKind, name: &str, qualifier: &str) -> FlowSite {
        FlowSite {
            kind,
            name: name.into(),
            qualifier: qualifier.into(),
            receiver_type: None,
            annotations: Default::default(),
            arguments: vec![Span::NOWHERE].into(),
            span: Span::NOWHERE,
        }
    }

    fn call(name: &str) -> FlowSite {
        site(FlowSiteKind::Call, name, "")
    }

    /// A call of a method of the related class `Shop`.
    fn shop(name: &str) -> FlowSite {
        FlowSite { receiver_type: Some("Shop".into()), ..site(FlowSiteKind::Call, name, "Shop") }
    }

    fn access(name: &str, kind: AccessKind) -> VariableAccess {
        VariableAccess { name: name.into(), kind, span: Span::NOWHERE, declaration: Span::NOWHERE }
    }

    fn graph(body: &str, sites: Vec<FlowSite>, accesses: Vec<VariableAccess>) -> ControlFlowGraph {
        let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        blocks[0].sites = sites;
        blocks[0].accesses = accesses;
        ControlFlowGraph::new(body, Span::NOWHERE, blocks, 0, 1).unwrap()
    }

    fn entry(name: &str, guarded: Vec<usize>) -> TaintEntry {
        TaintEntry::new(FlowSiteKind::Call, name, None, None, guarded)
    }

    /// A file calling methods of a related file: one checks its parameter against an allow-list,
    /// one sets a content type on its parameter, one calls that one with a read variable (so a
    /// rule's marks add sites to it), and one the file also declares, which the related one replaces.
    pub(in super::super) fn file() -> (Vec<ControlFlowGraph>, RelatedGraphs) {
        let own = vec![
            graph("App#run(1)", vec![call("load"), call("vet"), shop("respond"), call("relay"), call("price"), call("exec")], vec![access("x", AccessKind::Read)]),
            graph("Shop#price(1)", vec![call("load")], Vec::new()),
        ];
        let related = vec![
            graph("Shop#vet(1)", vec![site(FlowSiteKind::Call, "<allow-listed>", "p")], vec![access("p", AccessKind::Parameter)]),
            graph("Shop#respond(1)", vec![site(FlowSiteKind::ContentType, "text/plain", "r")], vec![access("r", AccessKind::Parameter)]),
            graph("Shop#relay(1)", vec![shop("respond"), call("load")], vec![access("x", AccessKind::Read)]),
            graph("Shop#price(1)", vec![call("rate")], Vec::new()),
        ];
        (own, RelatedGraphs::new(related))
    }

    fn specs() -> Vec<TaintSpec> {
        vec![
            TaintSpec::new(vec![entry("load", Vec::new())], vec![entry("exec", vec![0])], Vec::new(), Vec::new()),
            TaintSpec::new(vec![entry("rate", Vec::new())], vec![entry("exec", vec![0])], vec![entry("vet", Vec::new())], Vec::new()),
            TaintSpec::new(vec![entry("load", Vec::new())], vec![entry("respond", vec![0])], Vec::new(), vec![entry("relay", vec![0])]),
        ]
    }

    #[test]
    fn rules_that_share_the_facts_of_the_reached_methods_prepare_what_each_prepares_alone() {
        let (own, related) = file();
        let shared = FileShared::default();
        let facts = shared.facts(&own, &related);
        assert!(facts.checked.iter().any(|checked| !checked.is_empty()), "a reached method checks its parameter");
        assert!(facts.typed.iter().any(|typed| !typed.is_empty()), "a reached method types its parameter");
        for (index, spec) in specs().iter().enumerate() {
            let shared_prepared = prepare_shared(&own, &related, &shared, None, spec, true);
            let alone_prepared = prepare_alone(&own, &related, &FileShared::default(), None, spec, true);
            assert_eq!(shared_prepared.own, alone_prepared.own, "rule {index}: marked graphs");
            assert_eq!(shared_prepared.spec.dump(), alone_prepared.spec.dump(), "rule {index}: effective specification");
        }
    }

    /// A call of a method of the related class `lib`.
    fn lib(name: &str) -> FlowSite {
        FlowSite { receiver_type: Some("lib".into()), ..site(FlowSiteKind::Call, name, "lib") }
    }

    /// A chain of `count` files, each a method that passes its parameter to a sink and calls the
    /// next file's: the closure of a file is the files after it, so every closure differs.
    fn chain(count: usize) -> Vec<ControlFlowGraph> {
        (0..count)
            .map(|at| {
                let mut sites = vec![call("exec")];
                sites.extend((at + 1 < count).then(|| lib(&format!("g{}", at + 1))));
                graph(&format!("lib#g{at}(1)"), sites, vec![access("p", AccessKind::Parameter), access("p", AccessKind::Read)])
            })
            .collect()
    }

    /// The entries that the effective specifications of the files of a chain hold, summed.
    fn stored_in(chain: &[ControlFlowGraph], alone: bool) -> usize {
        let spec = TaintSpec::new(vec![entry("load", Vec::new())], vec![entry("exec", vec![0])], Vec::new(), Vec::new());
        let project = ProjectSummaries::of(chain, &spec);
        (0..chain.len())
            .map(|at| {
                let related = RelatedGraphs::new(chain[at + 1..].to_vec());
                let own = &chain[at..=at];
                let prepared = if alone {
                    prepare_alone(own, &related, &FileShared::default(), Some(&project), &spec, true)
                } else {
                    prepare_shared(own, &related, &FileShared::default(), Some(&project), &spec, true)
                };
                prepared.spec.stored()
            })
            .sum()
    }

    /// The derived entries of the methods a file reads from the project are shared, so what a file
    /// stores does not grow with its closure; building them per file (as `prepare_alone` does)
    /// grows with the square of the chain.
    #[test]
    fn the_entries_a_file_stores_do_not_grow_with_the_closure_of_a_chain() {
        let sizes = [100, 200, 400];
        let alone: Vec<usize> = sizes.iter().map(|size| stored_in(&chain(*size), true)).collect();
        let shared: Vec<usize> = sizes.iter().map(|size| stored_in(&chain(*size), false)).collect();
        assert!(alone[2] > alone[0] * 12, "the per-file build is quadratic, the measure sees it: {alone:?}");
        assert!(shared[2] <= shared[0] * 5, "the shared build is linear in the files: {shared:?}");
    }

    /// How many shared parts the file `own` builds and how many findings it has, with the summaries
    /// of the project of `own` and `related`.
    fn found_and_built(own: &[ControlFlowGraph], related: &[ControlFlowGraph]) -> (usize, usize) {
        let spec = TaintSpec::new(vec![entry("load", Vec::new())], vec![entry("exec", vec![0])], Vec::new(), Vec::new());
        let every: Vec<ControlFlowGraph> = own.iter().chain(related).cloned().collect();
        let project = ProjectSummaries::of(&every, &spec);
        let shared = FileShared::default();
        let found = found_unverified(own, &RelatedGraphs::new(related.to_vec()), &shared, Some(&project), &spec);
        (found.len(), shared.builds())
    }

    fn found_unverified(own: &[ControlFlowGraph], related: &RelatedGraphs, shared: &FileShared, project: Option<&ProjectSummaries>, spec: &TaintSpec) -> Vec<TaintFinding> {
        let admitted = project.is_none_or(|project| project.may_find_in(own, shared.own_sites(own), spec));
        if admitted { found_in(own, related, shared, project, spec, Keeping::ALL) } else { Vec::new() }
    }

    /// A method whose call of `source` is the argument of its call of `sink`.
    fn passing(body: &str, source: FlowSite, sink: FlowSite) -> ControlFlowGraph {
        let at = |start: usize, end: usize| Span::new(1, start + 1, 1, end + 1, start, end).unwrap();
        let sites = vec![FlowSite { arguments: Default::default(), span: at(5, 9), ..source }, FlowSite { arguments: vec![at(5, 9)].into(), span: at(0, 10), ..sink }];
        graph(body, sites, Vec::new())
    }

    /// The files around a file hold a source and a sink of the rule, so only its own sites tell that
    /// it has no finding: reading none of the methods it reaches keeps the work of a file from
    /// growing with the project.
    #[test]
    fn a_file_whose_own_sites_admit_no_finding_builds_nothing() {
        let related = chain(20);
        assert_eq!(found_and_built(&[graph("App#run(0)", vec![lib("rate")], Vec::new())], &related), (0, 0), "no source and no sink");
        assert_eq!(found_and_built(&[graph("App#run(0)", vec![lib("g0")], Vec::new())], &related), (0, 0), "a sink the project gives and no source");
        assert_eq!(found_and_built(&[graph("App#run(0)", vec![call("load")], Vec::new())], &related), (0, 0), "a source and no sink");
    }

    #[test]
    fn a_file_that_passes_a_source_to_a_method_of_the_project_or_of_two_files_is_analysed() {
        let related = chain(3);
        let (found, built) = found_and_built(&[passing("App#run(0)", call("load"), lib("g0"))], &related);
        assert!(found == 1 && built > 0, "the project gives the sink: {found} found, {built} built");
        let twice = vec![graph("lib#twin(1)", vec![call("rate")], Vec::new()), graph("lib#twin(1)", vec![call("exec")], Vec::new())];
        let (_, built) = found_and_built(&[graph("App#run(0)", vec![lib("twin")], Vec::new()), graph("App#go(0)", vec![call("load"), call("exec")], Vec::new())], &twice);
        assert!(built > 0, "a method that two files declare is read by the file itself");
        let spec = TaintSpec::new(vec![entry("load", Vec::new())], vec![entry("exec", vec![0])], Vec::new(), Vec::new());
        let project = ProjectSummaries::of(&twice, &spec);
        let own = [graph("App#run(0)", vec![lib("twin")], Vec::new())];
        assert!(project.may_find_in(&own, FileShared::default().own_sites(&own), &spec), "the project has no summary of the method");
    }

    /// The keys of the methods near a file that calls `called`, with the project of the file and `related`.
    fn near_keys(called: &str, related: &[ControlFlowGraph]) -> Option<Vec<String>> {
        let spec = TaintSpec::new(vec![entry("load", Vec::new())], vec![entry("exec", vec![0])], Vec::new(), Vec::new());
        let own = [passing("App#run(0)", call("load"), lib(called))];
        let every: Vec<ControlFlowGraph> = own.iter().chain(related).cloned().collect();
        // a file sees one of two graphs that declare a method when it does not depend on the other
        let around = RelatedGraphs::new(related.iter().filter(|graph| graph.span() == Span::NOWHERE).cloned().collect());
        let project = ProjectSummaries::of(&every, &spec);
        FileShared::default().near(&own, &around, &project).map(|near| near.methods.keys().cloned().collect())
    }

    /// The other declaration of a method that `twin` declares too, in a file no test file depends on.
    fn elsewhere(body: &str) -> ControlFlowGraph {
        let blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        ControlFlowGraph::new(body, Span::new(1, 1, 1, 2, 0, 1).unwrap(), blocks, 0, 1).unwrap()
    }

    #[test]
    fn a_file_reads_the_methods_it_names_and_not_those_behind_a_summary_of_the_project() {
        assert_eq!(near_keys("g0", &chain(50)), Some(vec!["lib#g0/1".to_owned()]));
        assert_eq!(found_and_built(&[passing("App#run(0)", call("load"), lib("g0"))], &chain(50)).0, 1);
    }

    #[test]
    fn a_method_the_project_does_not_know_is_followed_into_the_methods_it_names() {
        let mut related = chain(5);
        related.push(graph("lib#twin(1)", vec![lib("g3")], vec![access("p", AccessKind::Parameter)]));
        assert_eq!(near_keys("twin", &related).map(|keys| keys.len()), Some(1), "known, so not followed");
        related.push(elsewhere("lib#twin(1)"));
        assert_eq!(near_keys("twin", &related), Some(vec!["lib#g3/1".to_owned(), "lib#twin/1".to_owned()]));
    }

    #[test]
    fn a_followed_body_whose_check_a_membership_may_vouch_for_reads_every_method() {
        let checked = graph("lib#twin(1)", vec![site(FlowSiteKind::Call, "<null-checked>", "p")], vec![access("p", AccessKind::Parameter)]);
        assert!(near_keys("twin", std::slice::from_ref(&checked)).is_some(), "the project gives its summary");
        assert_eq!(near_keys("twin", &[checked, elsewhere("lib#twin(1)")]), None);
    }

    #[test]
    fn a_call_that_names_a_reached_method_by_its_class_is_followed() {
        let (own, related) = file();
        let shared = FileShared::default();
        let reach = shared.reach(&own, &related);
        let methods = reach.clone();
        let reused = Reused::new(shared.reached(&own, &related), &methods);
        let spec = &specs()[0];
        let declared = shared.declared(&own, &related);
        let alone = Unfollowed::of(declared, &methods, spec, None);
        let sharing = Unfollowed::of(declared, &methods, spec, Some(&reused));
        assert_eq!(sharing.apply(&own[0]), alone.apply(&own[0]));
        let respond = sharing.apply(&own[0]).blocks()[0].sites[2].clone();
        assert!(respond.annotations.is_empty(), "the reached qualifiers follow `Shop.respond`");
    }
}
