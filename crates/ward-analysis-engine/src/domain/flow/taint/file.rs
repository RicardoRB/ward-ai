//! Taint analysis of one file: the findings of every body of the file for one specification.

use super::callers::{self, Callers};
use super::fields::Fields;
use super::local::LocalMethod;
use super::member_lookup;
use super::shared::{ExternalIndex, Externals, FileShared, Reused};
use super::member_lookups::Lookups;
use super::spec::TaintSpec;
use super::catalog::{GraphCatalog, Quick};
use super::summary::{MethodSummary, ProjectSummaries, derived, summarized, summarized_shared};
use super::unfollowed::{Declared, Unfollowed};
use super::{analysis, fields};
use super::{bound_getters, dispatched, guarded_calls, typed_calls};
use crate::domain::flow::RelatedGraphs;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet, BTreeMap, BTreeSet};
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
    let flowing = project.filter(|project| project.follows_flows());
    if !may_find(graphs, related, shared, spec, flowing) {
        return Vec::new();
    }
    let Prepared { own, spec: effective, fields } = prepare_with(graphs, related, shared, project, spec, members);
    let run_spec = match flowing {
        Some(_) if !fields.is_empty() => Cow::Owned(fields::with_statics(&effective, &fields)),
        _ => Cow::Borrowed(&effective),
    };
    let mut found: Vec<TaintFinding> = own
        .iter()
        .flat_map(|graph| analysis::run(graph, &fields::spec_for(graph, &run_spec, &fields)))
        .collect();
    if let Some(project) = flowing {
        let mut reported: BTreeSet<usize> = found.iter().map(|finding| finding.sink.span.start_line()).collect();
        found.extend(callers::findings(graphs, &own, spec, &run_spec, &fields, project, &mut reported));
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
    verify_preparation(graphs, related, project, declared, members, &prepared);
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
    let spec = &bound_getters::extended(declared, || shared.bound(graphs, related));
    let reach = shared.reach(graphs, related);
    let (graphs, methods) = called_methods(graphs, related, shared, spec);
    let graphs = &graphs;
    let reused = Reused::new(reach, shared.facts(graphs, related), &methods);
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
    followed(own, &methods, spec, effective, project, Some(&reused))
}

/// The graphs with their dispatched calls resolved, and the methods they call: those defined in
/// the graphs themselves and those that `shared` reaches in related files.
fn called_methods(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    shared: &FileShared,
    spec: &TaintSpec,
) -> (Vec<ControlFlowGraph>, BTreeMap<String, LocalMethod>) {
    let reach = shared.reach(graphs, related);
    let graphs = dispatched::apply(graphs, shared.known(graphs, related), spec);
    let called = call_keys(&graphs);
    let mut methods = LocalMethod::index(&graphs);
    methods.retain(|_, method| called.contains(&method.name_key()));
    methods.extend(reach.iter().map(|(key, method)| (key.clone(), method.clone())));
    (graphs, methods)
}

/// The preparation with the fields that the file's classes store tainted values into. A project
/// that follows flows lets a method that reads such a field (a getter) return a tainted value, so
/// the summaries are made again once the fields are known.
fn followed(
    own: Vec<ControlFlowGraph>,
    methods: &BTreeMap<String, LocalMethod>,
    spec: &TaintSpec,
    mut effective: TaintSpec,
    project: Option<&ProjectSummaries>,
    reused: Option<&Reused<'_>>,
) -> Prepared {
    let flowing = project.filter(|project| project.follows_flows());
    let known = flowing.map(|project| project.fields.clone()).unwrap_or_default();
    let mut fields = fields::seeded(&own, &effective, known, flowing.is_some());
    if flowing.is_some() && methods.values().any(|method| fields::method_reads_tainted(method, &fields)) {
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
    project: Option<&ProjectSummaries>,
    declared: &TaintSpec,
    members: bool,
    prepared: &Prepared,
) {
    let alone = prepare_alone(graphs, related, project, declared, members);
    assert!(
        alone.own == prepared.own && alone.spec.dump() == prepared.spec.dump() && alone.fields == prepared.fields,
        "shared taint part `reached method facts` changed the preparation of a file for one rule"
    );
}

/// The preparation of `prepare_with` with every part built for the file alone and nothing read
/// from the facts of its reached methods.
#[cfg(any(test, feature = "verify-shared"))]
fn prepare_alone(
    graphs: &[ControlFlowGraph],
    related: &RelatedGraphs,
    project: Option<&ProjectSummaries>,
    declared: &TaintSpec,
    members: bool,
) -> Prepared {
    let alone = RelatedGraphs::new(related.iter().cloned().collect());
    let related = &alone;
    let shared = FileShared::default();
    let spec = &bound_getters::extended(declared, || shared.bound(graphs, related));
    let (graphs, methods) = called_methods(graphs, related, &shared, spec);
    let graphs = &graphs;
    let facts = super::shared::ReachFacts::default();
    let reused = Reused { facts: &facts, at: vec![None; methods.len()] };
    let reading = Reading::File { reused: &reused, project };
    let (own, methods) = marked(graphs, related, shared.declared(graphs, related), methods, spec, members, &reading);
    let effective = if methods.is_empty() {
        spec.clone()
    } else {
        summarized(spec, &methods, &own, project, Some(&reused), &Fields::new())
    };
    followed(own, &methods, spec, effective, project, Some(&reused))
}

/// What the project knows of its methods: the summary of each, and with `flows` the fields that
/// its classes store tainted values into and what callers pass to each method.
pub(super) struct ProjectAnalysis {
    pub(super) methods: BTreeMap<String, (LocalMethod, Option<MethodSummary>)>,
    pub(super) fields: Fields,
    /// The names of the methods that read a field that is tainted in their class.
    pub(super) readers: BTreeSet<String>,
    pub(super) callers: Callers,
}

/// The summaries of every method of `graphs` that a call reaches, all of them taken as methods of
/// related files with no file of their own around them, for the project-wide summaries of `declared`.
/// With `flows` every graph is marked as well, for the fields and callers (see `callers`).
pub(super) fn project_summaries(graphs: &[ControlFlowGraph], declared: &TaintSpec, flows: bool) -> ProjectAnalysis {
    let bound = bound_getters::types_of(graphs.iter());
    let spec = &bound_getters::extended(declared, || &bound);
    let methods = reach_through(&ExternalIndex::of(graphs.iter(), None), |at| &graphs[at], &(0..0), &call_keys(graphs), &[], None);
    let related = RelatedGraphs::new(graphs.to_vec());
    let every: &[ControlFlowGraph] = if flows { graphs } else { &[] };
    let (own, methods) = marked(every, &related, &Declared::of(graphs.iter(), None), methods, spec, true, &Reading::Project);
    let mut fields = Fields::new();
    let (mut summaries, history) = super::summary::computed_recorded(spec, &methods, &fields);
    let mut callers = Callers::new();
    let mut readers = BTreeSet::new();
    if flows {
        fields = fields::seeded(&own, &derived(spec, &methods, &summaries), Fields::new(), true);
        if methods.values().any(|method| fields::method_reads_tainted(method, &fields)) {
            summaries = super::summary::computed_after(spec, &methods, &fields, &history);
            #[cfg(any(test, feature = "verify-shared"))]
            assert!(
                summaries == super::summary::computed(spec, &methods, None, None, &fields),
                "the summaries that start from the rounds without fields differ from those made again"
            );
            fields = fields::seeded(&own, &derived(spec, &methods, &summaries), fields, true);
        }
        drop(history);
        readers = methods.values().filter(|method| fields::method_reads_tainted(method, &fields)).map(|method| method.name.clone()).collect();
        let effective = derived(spec, &methods, &summaries);
        let run_spec = if fields.is_empty() { effective } else { let widened = fields::with_statics(&effective, &fields); drop(effective); widened };
        callers = callers::of(&own, &methods, &summaries, &run_spec, &fields);
    }
    let methods = methods
        .into_iter()
        .map(|(key, method)| {
            let summary = summaries.get(&key).cloned();
            (key, (method, summary))
        })
        .collect();
    ProjectAnalysis { methods, fields, readers, callers }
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
    reading: &Reading<'_>,
) -> (Vec<ControlFlowGraph>, BTreeMap<String, LocalMethod>) {
    let reused = reading.reused();
    let unfollowed = Unfollowed::of(declared, &methods, spec, reused);
    let lookups = Lookups::over(&methods, graphs, related, spec);
    let typing = typed_calls::typing(&methods, reused);
    let checking = guarded_calls::checking(&methods, reused);
    let marks = |graph: &ControlFlowGraph| {
        let checked = guarded_calls::apply(graph, &checking);
        let typed = typed_calls::apply(&checked, &typing);
        if members { unfollowed.apply(&lookups.apply(&typed)) } else { unfollowed.apply(&typed) }
    };
    // Every rewrite reads the methods as they were, so the marked graphs are made first and
    // swapped in afterwards, without a copy of the methods.
    let marked: Vec<Option<ControlFlowGraph>> = methods
        .iter()
        .map(|(key, method)| reading.analysed(key, method).then(|| marks(&method.graph)))
        .collect();
    // In the project every graph is marked and nearly each is the body of a method marked above,
    // so it takes that method's marked graph; a file's few graphs are marked as they are.
    let mut at: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut listed: Vec<&LocalMethod> = Vec::new();
    if matches!(reading, Reading::Project) {
        listed = methods.values().collect();
        for (index, method) in methods.values().enumerate() {
            at.entry(method.graph.body()).or_default().push(index);
        }
    }
    let own: Vec<ControlFlowGraph> = graphs
        .iter()
        .map(|graph| {
            let same = at.get(graph.body()).and_then(|found| found.iter().copied().find(|index| listed[*index].graph == *graph));
            same.and_then(|index| marked[index].clone()).unwrap_or_else(|| marks(graph))
        })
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

/// How `marked` reads the methods: for the project, every method is analysed and nothing is
/// reused; for a file, the reached methods' facts come from `reused`, and a method whose summary
/// the project gives is read, never analysed, so not marked.
enum Reading<'r> {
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
pub(super) fn reach_through<'g>(
    index: &dyn Externals,
    graph_at: impl Fn(usize) -> &'g ControlFlowGraph,
    skipped: &Range<usize>,
    called: &BTreeSet<String>,
    own: &[ControlFlowGraph],
    catalog: Option<&GraphCatalog>,
) -> BTreeMap<String, LocalMethod> {
    let mut found: BTreeMap<String, LocalMethod> = BTreeMap::new();
    let mut pending: Vec<String> = called.iter().cloned().collect();
    let mut visited: HashSet<String, Quick> = HashSet::default();
    let own_keys: BTreeSet<String> = own
        .iter()
        .filter_map(LocalMethod::signature)
        .map(|signature| signature.name_key())
        .collect();
    while let Some(name) = pending.pop() {
        if !visited.insert(name.clone()) {
            continue;
        }
        for key in index.named(&name) {
            if found.contains_key(&**key) || own_keys.contains(&**key) {
                continue;
            }
            let Some(graph) = index.unique(key, skipped).map(&graph_at) else {
                continue;
            };
            let held = catalog.and_then(|catalog| catalog.get(graph));
            let Some(method) = held.map_or_else(|| LocalMethod::parse(graph).map(|method| method.into_external(false)), |held| held.method.clone()) else {
                continue;
            };
            match held {
                Some(held) => pending.extend(held.calls.iter().cloned()),
                None => pending.extend(call_keys(std::slice::from_ref(graph))),
            }
            found.insert(key.to_string(), method);
        }
    }
    found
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
            name: name.to_owned(),
            qualifier: qualifier.to_owned(),
            receiver_type: None,
            annotations: Vec::new(),
            arguments: vec![Span::NOWHERE],
            span: Span::NOWHERE,
        }
    }

    fn call(name: &str) -> FlowSite {
        site(FlowSiteKind::Call, name, "")
    }

    /// A call of a method of the related class `Shop`.
    fn shop(name: &str) -> FlowSite {
        FlowSite { receiver_type: Some("Shop".to_owned()), ..site(FlowSiteKind::Call, name, "Shop") }
    }

    fn access(name: &str, kind: AccessKind) -> VariableAccess {
        VariableAccess { name: name.to_owned(), kind, span: Span::NOWHERE, declaration: Span::NOWHERE }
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
            let alone_prepared = prepare_alone(&own, &related, None, spec, true);
            assert_eq!(shared_prepared.own, alone_prepared.own, "rule {index}: marked graphs");
            assert_eq!(shared_prepared.spec.dump(), alone_prepared.spec.dump(), "rule {index}: effective specification");
        }
    }

    /// A call of a method of the related class `lib`.
    fn lib(name: &str) -> FlowSite {
        FlowSite { receiver_type: Some("lib".to_owned()), ..site(FlowSiteKind::Call, name, "lib") }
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
                    prepare_alone(own, &related, Some(&project), &spec, true)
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

    #[test]
    fn a_call_that_names_a_reached_method_by_its_class_is_followed() {
        let (own, related) = file();
        let shared = FileShared::default();
        let reach = shared.reach(&own, &related);
        let methods = reach.clone();
        let reused = Reused::new(reach, shared.facts(&own, &related), &methods);
        let spec = &specs()[0];
        let declared = shared.declared(&own, &related);
        let alone = Unfollowed::of(declared, &methods, spec, None);
        let sharing = Unfollowed::of(declared, &methods, spec, Some(&reused));
        assert_eq!(sharing.apply(&own[0]), alone.apply(&own[0]));
        let respond = sharing.apply(&own[0]).blocks()[0].sites[2].clone();
        assert!(respond.annotations.is_empty(), "the reached qualifiers follow `Shop.respond`");
    }
}
