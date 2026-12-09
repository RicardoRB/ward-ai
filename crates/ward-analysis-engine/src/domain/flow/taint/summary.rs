//! The summaries of the methods of one file: what a method returns, which of its parameters reach
//! a sink and whether its result is clean whatever it is passed. A round of summaries runs the
//! analysis of each method with the summaries of the round before added to the specification.
//!
//! A method that proves a parameter for a validated kind (see `validating`) also has a summary.

use super::analysis;
use super::entry::TaintEntry;
use super::local::{LocalMethod, MARK};
use super::returns::returns_value;
use super::spans::{has_sink, has_source, may_reach_sink};
use super::spec::TaintSpec;
use super::validating::{self, Validated};
use std::collections::HashMap;
use crate::domain::flow::ReachingDefinitions;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSiteKind};

/// How many rounds of summaries run, which also bounds recursion.
const MAX_ROUNDS: usize = 4;

/// What the callers of one method need to know about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MethodSummary {
    pub returns_taint: bool,
    pub sink_parameters: BTreeSet<usize>,
    pub clean_result: bool,
    pub validated: Validated,
    pub return_assumptions: Vec<String>,
    pub sink_assumptions: Vec<String>,
}

/// The summary of every method of the related files of a project for one specification, computed
/// once for the whole project with every method taken as a method of a related file (see
/// `file::project_summaries`). A file reads the summary of every method of a related file from
/// here instead of computing it in its own context, so the summary no longer depends on the file:
/// a call in a related method that the file's own methods would answer is not followed into them.
#[derive(Debug, Default)]
pub struct ProjectSummaries {
    found: HashMap<MethodId, Option<MethodSummary>>,
}

impl ProjectSummaries {
    /// The summaries of the methods of `graphs` for `spec`.
    #[must_use]
    pub fn of(graphs: &[ControlFlowGraph], spec: &TaintSpec) -> Self {
        let found = super::file::project_summaries(graphs, spec)
            .into_iter()
            .map(|(key, (method, summary))| (MethodId::of(&key, &method), summary))
            .collect();
        Self { found }
    }

    /// How many methods have a summary or are known to have none.
    #[must_use]
    pub fn len(&self) -> usize {
        self.found.len()
    }

    /// Whether the project has no method.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.found.is_empty()
    }

    /// Whether the project has the summary of the method of a related file.
    pub(super) fn knows(&self, key: &str, method: &LocalMethod) -> bool {
        method.external && self.get(key, method).is_some()
    }

    fn get(&self, key: &str, method: &LocalMethod) -> Option<&Option<MethodSummary>> {
        self.found.get(&MethodId::of(key, method))
    }
}

/// A method of the project: its key (`owner#name/arity`, which no two related methods share, see
/// `LocalMethod::index_external`), the name of its body and where the body is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct MethodId {
    key: String,
    body: String,
    span: ward_analysis_api::domain::ir::Span,
}

impl MethodId {
    fn of(key: &str, method: &LocalMethod) -> Self {
        Self { key: key.to_owned(), body: method.graph.body().to_owned(), span: method.graph.span() }
    }
}

/// The specification plus the entries that the summaries of the methods of `own` give, or the
/// specification itself when no method can have a summary.
pub(super) fn summarized(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    own: &[ControlFlowGraph],
    project: Option<&ProjectSummaries>,
) -> TaintSpec {
    derived(spec, methods, &summaries(spec, methods, own, project))
}

/// The summaries of `methods`, empty when no method can have one. With `project`, a method whose
/// summary does not depend on the file takes the project's in every round.
pub(super) fn summaries(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    own: &[ControlFlowGraph],
    project: Option<&ProjectSummaries>,
) -> BTreeMap<String, MethodSummary> {
    let relevant = methods
        .values()
        .any(|method| has_source(&method.graph, spec) || may_reach_sink(&method.graph, spec))
        || own
        .iter()
        .any(|graph| has_source(graph, spec) && has_sink(graph, spec));
    if !relevant {
        return BTreeMap::new();
    }
    computed(spec, methods, project)
}

/// The summaries of `methods`, without the shortcut of `summaries` for a file whose methods touch
/// no source or sink: the project computes every summary, since a file that reads one may need
/// it, such as the summary of a validator.
pub(super) fn computed(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    project: Option<&ProjectSummaries>,
) -> BTreeMap<String, MethodSummary> {
    let rounds = Rounds::of(methods);
    let fixed = project.map_or_else(|| vec![None; methods.len()], |project| fixed(methods, project));
    let mut known = BTreeMap::new();
    let mut changed = None;
    for _ in 0..MAX_ROUNDS {
        let next = summarize(&derived(spec, methods, &known), &rounds, &known, changed.as_ref(), &fixed);
        if next == known {
            break;
        }
        changed = Some(changed_names(methods, &known, &next));
        known = next;
    }
    known
}

/// The project's summary of each method of a related file that the project knows; `None` for the
/// file's own methods, whose summaries the file computes.
fn fixed(methods: &BTreeMap<String, LocalMethod>, project: &ProjectSummaries) -> Vec<Option<Option<MethodSummary>>> {
    methods
        .iter()
        .map(|(key, method)| {
            if method.external { project.get(key, method).cloned() } else { None }
        })
        .collect()
}

/// What every round of one file reads about its methods: the reaching definitions of each graph,
/// built once and shared by the rounds and by the graph with a tainted parameter (which has the
/// same accesses), and the method names each graph names in a site.
struct Rounds<'m> {
    methods: &'m BTreeMap<String, LocalMethod>,
    reaching: Vec<OnceCell<ReachingDefinitions>>,
    named: Vec<BTreeSet<&'m str>>,
}

impl<'m> Rounds<'m> {
    fn of(methods: &'m BTreeMap<String, LocalMethod>) -> Self {
        Self {
            methods,
            reaching: methods.values().map(|_| OnceCell::new()).collect(),
            named: methods.values().map(|method| named(&method.graph)).collect(),
        }
    }
}

/// The names a summary entry of another method can match in a site of `graph`: the name of every
/// site, and the method that a validated use names (`kind:method@index`).
fn named(graph: &ControlFlowGraph) -> BTreeSet<&str> {
    let mut names = BTreeSet::new();
    for site in graph.blocks().iter().flat_map(|block| block.sites.iter()) {
        names.insert(site.name.as_str());
        let used = site.name.split_once(':').and_then(|(_, rest)| rest.rsplit_once('@'));
        if let Some((method, _)) = used {
            names.insert(method);
        }
    }
    names
}

/// The names of the methods whose summary differs between two rounds.
fn changed_names(
    methods: &BTreeMap<String, LocalMethod>,
    before: &BTreeMap<String, MethodSummary>,
    after: &BTreeMap<String, MethodSummary>,
) -> BTreeSet<String> {
    methods
        .iter()
        .filter(|(key, _)| before.get(*key) != after.get(*key))
        .map(|(_, method)| method.name.clone())
        .collect()
}

/// The summaries of a round. A method with a fixed summary keeps it. A method none of whose sites names a method whose summary changed in
/// the round before (`changed`, every method in the first round) reads the same entries as in
/// that round, so it keeps its summary.
fn summarize(
    spec: &TaintSpec,
    rounds: &Rounds<'_>,
    previous: &BTreeMap<String, MethodSummary>,
    changed: Option<&BTreeSet<String>>,
    fixed: &[Option<Option<MethodSummary>>],
) -> BTreeMap<String, MethodSummary> {
    let seeded = with_parameter_source(spec);
    let kinds = validating::kinds(spec);
    let validating: BTreeMap<String, Validated> = previous
        .iter()
        .map(|(key, summary)| (key.clone(), summary.validated.clone()))
        .collect();
    rounds
        .methods
        .iter()
        .enumerate()
        .filter_map(|(index, (key, method))| {
            if let Some(summary) = &fixed[index] {
                return summary.clone().map(|summary| (key.clone(), summary));
            }
            let same = changed.is_some_and(|names| !rounds.named[index].iter().any(|name| names.contains(*name)));
            if same {
                return previous.get(key).map(|summary| (key.clone(), summary.clone()));
            }
            let validated = validating::of(method, &kinds, rounds.methods, &validating);
            of(method, spec, &seeded, validated, &rounds.reaching[index]).map(|summary| (key.clone(), summary))
        })
        .collect()
}

fn of(
    method: &LocalMethod,
    spec: &TaintSpec,
    seeded: &TaintSpec,
    validated: Validated,
    reaching: &OnceCell<ReachingDefinitions>,
) -> Option<MethodSummary> {
    let returned = analysis::returned_reusing(&method.graph, spec, reaching);
    let flows = sink_flows(method, seeded, reaching);
    let clean = returned.is_none() && flows.is_empty() && clean_result(method, seeded, reaching);
    if returned.is_none() && !clean && flows.is_empty() && validated.is_empty() {
        return None;
    }
    Some(MethodSummary {
        returns_taint: returned.is_some(),
        sink_parameters: flows.keys().copied().collect(),
        clean_result: clean,
        validated,
        return_assumptions: returned.map(|taint| taint.assumptions).unwrap_or_default(),
        sink_assumptions: sink_assumptions(&flows),
    })
}

/// The parameters that reach a sink, each with the assumptions of its best flow.
fn sink_flows(
    method: &LocalMethod,
    seeded: &TaintSpec,
    reaching: &OnceCell<ReachingDefinitions>,
) -> BTreeMap<usize, Vec<String>> {
    let parameters = method.parameters();
    let mut sinks = BTreeMap::new();
    if parameters.len() != method.arity || !may_reach_sink(&method.graph, seeded) {
        return sinks;
    }
    for (index, parameter) in parameters.iter().enumerate() {
        let marked = method.with_tainted_parameter(parameter);
        let best = analysis::run_reusing(&marked, seeded, reaching)
            .into_iter()
            .filter(|finding| finding.source == MARK)
            .map(|finding| finding.assumptions)
            .min_by_key(Vec::len);
        if let Some(assumed) = best {
            sinks.insert(index, assumed);
        }
    }
    sinks
}

/// The assumptions of a method's sink entry, which lists all its sink parameters.
fn sink_assumptions(flows: &BTreeMap<usize, Vec<String>>) -> Vec<String> {
    if flows.values().any(Vec::is_empty) {
        return Vec::new();
    }
    let all: BTreeSet<&String> = flows.values().flatten().collect();
    all.into_iter().cloned().collect()
}

/// Whether a call of the method gives a clean value whatever it is passed: it returns a value and
/// no parameter reaches a returned value.
fn clean_result(method: &LocalMethod, seeded: &TaintSpec, reaching: &OnceCell<ReachingDefinitions>) -> bool {
    let parameters = method.parameters();
    if parameters.is_empty() || parameters.len() != method.arity || !returns_value(&method.graph) {
        return false;
    }
    parameters.iter().all(|parameter| {
        analysis::returned_reusing(&method.with_tainted_parameter(parameter), seeded, reaching).is_none()
    })
}

fn with_parameter_source(spec: &TaintSpec) -> TaintSpec {
    let mut seeded = spec.clone();
    seeded.sources.push(TaintEntry::new(
        FlowSiteKind::Parameter,
        MARK,
        None,
        None,
        Vec::new(),
    ));
    seeded
}

/// The specification plus a source, sink or sanitizer entry per summarized method and qualifier.
fn derived(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    summaries: &BTreeMap<String, MethodSummary>,
) -> TaintSpec {
    let mut all = spec.clone();
    for (key, method) in methods {
        let Some(summary) = summaries.get(key) else {
            continue;
        };
        for qualifier in method.qualifiers() {
            // a call of a function of another module names that module as its receiver type
            let receiver = method.receiver().filter(|owner| *owner == qualifier);
            let call = |arguments: Vec<usize>| {
                TaintEntry::new(
                    FlowSiteKind::Call,
                    method.name.clone(),
                    receiver.clone(),
                    Some(qualifier.clone()),
                    arguments,
                )
            };
            if summary.returns_taint {
                all.sources
                    .push(call(Vec::new()).assuming(summary.return_assumptions.clone()));
            }
            if summary.clean_result {
                all.sanitizers.push(call(Vec::new()));
            }
            if !summary.sink_parameters.is_empty() {
                let arguments = summary.sink_parameters.iter().copied().collect();
                all.sinks
                    .push(call(arguments).assuming(summary.sink_assumptions.clone()));
            }
            for (what, parameters) in &summary.validated {
                for index in parameters {
                    all.sanitizers.push(validating::use_entry(
                        method,
                        receiver.clone(),
                        &qualifier,
                        what,
                        *index,
                    ));
                }
            }
        }
    }
    all
}
