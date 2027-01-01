//! The summaries of the methods of one file: what a method returns, which of its parameters reach
//! a sink and whether its result is clean whatever it is passed. A round of summaries runs the
//! analysis of each method with the summaries of the round before added to the specification.
//!
//! A method that proves a parameter for a validated kind (see `validating`) also has a summary.

use super::halves;
use super::analysis;
use super::callers::{Caller, key_of};
use super::entry::{Halves, TaintEntry};
use super::fields::{self, Fields};
use super::file::ProjectAnalysis;
use super::local::{LocalMethod, MARK};
use super::overlay::{DerivedBase, Given, Members, Overlay};
use super::returns::returns_value;
use super::spans::{has_sink, has_source, may_reach_sink};
use super::project_shared::ProjectShared;
use super::stored_rounds::{Pass, RoundStore};
use super::shared::{Reused, SiteIndex, SiteNames, site_count};
use super::bound_getters;
use super::spec::{Entries, TaintSpec};
use super::validating::{self, Validated};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use crate::domain::flow::ReachingDefinitions;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSiteKind};

/// How many rounds of summaries run, which also bounds recursion.
pub(super) const MAX_ROUNDS: usize = 4;

/// What the callers of one method need to know about it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct MethodSummary {
    pub returns_taint: bool,
    /// Which halves of a returned result are tainted: every tainted value may be an `Err(..)`, or a
    /// success value.
    pub halves: Halves,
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
    /// Where the body of each method is; the rules of one project share it.
    bodies: Arc<HashMap<String, MethodBody>>,
    /// The summary of each method that has one; no entry holds `None`.
    found: BTreeMap<String, Option<MethodSummary>>,
    /// The entries that the summaries give, for the files to read the ones of their methods.
    derived: Arc<DerivedBase>,
    /// The fields that a method of the project stores a tainted value into, by class (see
    /// `fields`); empty unless the summaries follow flows through the project.
    pub(super) fields: Fields,
    /// The names of the methods that read a field that is tainted in their class.
    readers: BTreeSet<String>,
    /// For each method that a caller in the project passes a tainted value to, the parameters and
    /// the flow that taints them (see `callers`); empty unless the summaries follow flows.
    callers: HashMap<String, (MethodBody, BTreeMap<usize, Caller>)>,
    flows: bool,
    /// The names of the methods whose key two graphs of the project declare: a file that reaches
    /// one of the two reads its body, since the project has no summary of it.
    ambiguous: HashSet<String>,
    /// The names of the methods whose summary makes a call of them a source, and a sink.
    source_calls: HashSet<String>,
    sink_calls: HashSet<String>,
}

// The flows of a summary.
impl ProjectSummaries {
    /// The summaries of the methods of `graphs` for `spec`.
    #[must_use]
    pub fn of(graphs: &[ControlFlowGraph], spec: &TaintSpec) -> Self {
        Self::following(graphs, spec, false)
    }

    /// Like `of`; with `flows` the project also gives what the files read from each other besides
    /// the summaries: the fields of one class that another class reads (a static field, or what a
    /// getter returns) and the values that callers pass to each method, so that the file of a
    /// method that reaches a sink reports the sink too.
    #[must_use]
    pub fn following(graphs: &[ControlFlowGraph], spec: &TaintSpec, flows: bool) -> Self {
        Self::shared(&ProjectShared::of(graphs.to_vec()), spec, flows)
    }

    /// Like `following` over the graphs of `shared`, reading what no specification changes from it.
    #[must_use]
    pub fn shared(shared: &ProjectShared, spec: &TaintSpec, flows: bool) -> Self {
        Self::stored(shared, spec, flows, None)
    }

    /// Like `shared`, with the rounds that `store` keeps of this rule's pass `at`.
    pub(crate) fn stored(shared: &ProjectShared, spec: &TaintSpec, flows: bool, store: Option<(&RoundStore<'_>, usize)>) -> Self {
        let pass = store.map(|(store, at)| Pass { store, at });
        Self::from_analysis(super::project_rule::analysis(shared, spec, flows, pass), flows)
    }

    /// Verify mode: `following` with nothing shared, every method marked and analysed for `spec`.
    #[cfg(any(test, feature = "verify-shared"))]
    pub(crate) fn alone(graphs: &[ControlFlowGraph], spec: &TaintSpec, flows: bool) -> Self {
        Self::from_analysis(super::file::project_summaries(graphs, spec, flows), flows)
    }

    fn from_analysis(analysed: ProjectAnalysis, flows: bool) -> Self {
        let ProjectAnalysis { bodies, summaries, derived, fields, readers, callers, ambiguous } = analysed;
        let callers = callers
            .into_iter()
            .filter_map(|(key, parameters)| {
                let body = bodies.get(&key)?.clone();
                Some((key, (body, parameters)))
            })
            .collect();
        let (source_calls, sink_calls) = (derived.names(Entries::Sources), derived.names(Entries::Sinks));
        Self { source_calls, sink_calls, bodies, found: summaries.into_iter().map(|(key, summary)| (key, Some(summary))).collect(), derived, fields, readers, callers, flows, ambiguous }
    }

    /// Whether a file whose sites are `index` may read a source that only the project gives it: a
    /// read of a tainted field of a class, a call of a method that reads one, or a method that
    /// callers pass a tainted value to.
    pub(super) fn feeds(&self, graphs: &[ControlFlowGraph], index: &dyn SiteNames) -> bool {
        self.fields.values().flatten().any(|name| index.has_name(FlowSiteKind::MemberRead, name, None))
            || self.readers.iter().any(|name| index.has_name(FlowSiteKind::Call, name, None))
            || (!self.callers.is_empty() && graphs.iter().any(|graph| key_of(graph).is_some_and(|key| self.callers_of(&key, graph).is_some())))
    }

    /// Whether a file whose own sites are `own` may have a finding of `spec`. A finding joins a
    /// source and a sink that sites of one of the file's graphs match, and each is an entry of the
    /// specification or a call of a method: one the project gives such an entry, one whose body the
    /// file reads itself (`ambiguous`), or one of the file's own, which again needs such a site in
    /// the file. The sites are judged by name alone, so a false answer proves there is no finding.
    pub(super) fn may_find_in(&self, graphs: &[ControlFlowGraph], own: &SiteIndex, spec: &TaintSpec) -> bool {
        let calls = |names: &HashSet<String>| own.calls().any(|name| names.contains(name));
        let unread = calls(&self.ambiguous);
        let sink = unread || spec.sinks.iter().any(|entry| entry.may_occur_in(own)) || calls(&self.sink_calls);
        sink && (unread
            || spec.sources.iter().any(|entry| entry.may_occur_in(own))
            || bound_getters::may_read(spec, own)
            || calls(&self.source_calls)
            || (self.flows && self.feeds(graphs, own)))
    }

    /// The names of the methods that read a field that is tainted in their class.
    pub(super) fn readers(&self) -> impl Iterator<Item = &String> {
        self.readers.iter()
    }

    /// Whether the project follows flows through fields and callers (see `following`).
    pub(super) fn follows_flows(&self) -> bool {
        self.flows
    }
}

// Callers and lookups.
impl ProjectSummaries {
    /// Whether callers in the project pass a tainted value to some method.
    pub(super) fn has_callers(&self) -> bool {
        !self.callers.is_empty()
    }

    /// The parameters of the method of `key` whose body is `graph` that callers in the project
    /// pass a tainted value to, with that value's flow.
    pub(super) fn callers_of(&self, key: &str, graph: &ControlFlowGraph) -> Option<&BTreeMap<usize, Caller>> {
        self.callers.get(key).filter(|(body, _)| body.is(graph)).map(|(_, parameters)| parameters)
    }

    /// How many methods have a summary or are known to have none.
    #[must_use]
    pub fn len(&self) -> usize {
        self.bodies.len()
    }

    /// Whether the project has no method.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty()
    }

    /// Whether the project has the summary of the method of a related file.
    pub(super) fn knows(&self, key: &str, method: &LocalMethod) -> bool {
        method.external && self.get(key, method).is_some()
    }

    fn get(&self, key: &str, method: &LocalMethod) -> Option<&Option<MethodSummary>> {
        self.summary_of(key, &method.graph)
    }

    /// The project's summary of the method of `key` whose body is `graph`: `Some(None)` when the
    /// project knows it has none, `None` when the project does not know the method.
    pub(super) fn summary_of(&self, key: &str, graph: &ControlFlowGraph) -> Option<&Option<MethodSummary>> {
        self.bodies.get(key).filter(|body| body.is(graph)).map(|_| self.found.get(key).unwrap_or(&None))
    }
}

// Verify mode: the summaries of the slim graphs against those of the full ones.
#[cfg(any(test, feature = "verify-shared"))]
impl ProjectSummaries {
    /// The first part of these summaries that differs from `other`, with the method it is of.
    #[must_use]
    pub(crate) fn difference(&self, other: &Self) -> Option<String> {
        differing("summary of", &*self.bodies, &*other.bodies)
            .or_else(|| differing("summary of", &self.found, &other.found))
            .or_else(|| differing("callers of", &self.callers, &other.callers))
            .or_else(|| (self.derived.dump() != other.derived.dump()).then(|| "derived entries".to_owned()))
            .or_else(|| (self.fields != other.fields).then(|| "tainted fields".to_owned()))
            .or_else(|| (self.readers != other.readers).then(|| "methods that read a tainted field".to_owned()))
            .or_else(|| (self.ambiguous != other.ambiguous).then(|| "ambiguous methods".to_owned()))
            .or_else(|| (self.source_calls != other.source_calls).then(|| "calls that are sources".to_owned()))
            .or_else(|| (self.sink_calls != other.sink_calls).then(|| "calls that are sinks".to_owned()))
    }
}

/// `part` and the first key, in order, whose value differs between `one` and `other`.
#[cfg(any(test, feature = "verify-shared"))]
fn differing<'m, V: PartialEq + 'm, M>(part: &str, one: &'m M, other: &'m M) -> Option<String>
where
    &'m M: IntoIterator<Item = (&'m String, &'m V)>,
{
    let (one, other): (BTreeMap<&String, &V>, BTreeMap<&String, &V>) = (one.into_iter().collect(), other.into_iter().collect());
    let keys: BTreeSet<&String> = one.keys().chain(other.keys()).copied().collect();
    keys.into_iter().find(|key| one.get(key) != other.get(key)).map(|key| format!("{part} {key}"))
}

/// Where the body of a method of the project is. Its key (`owner#name/arity`) names it, since no two
/// related methods share one (see `ExternalIndex`), and a file's method of that key is the project's
/// when its body is the same: same name and same place.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct MethodBody {
    body: String,
    span: ward_analysis_api::domain::ir::Span,
}

impl MethodBody {
    /// The bodies of `methods`, by key.
    pub(super) fn of_all(methods: &BTreeMap<String, LocalMethod>) -> Arc<HashMap<String, Self>> {
        Arc::new(methods.iter().map(|(key, method)| (key.clone(), Self::of(method))).collect())
    }

    fn of(method: &LocalMethod) -> Self {
        Self { body: method.graph.body().to_owned(), span: method.graph.span() }
    }

    fn is(&self, graph: &ControlFlowGraph) -> bool {
        self.span == graph.span() && self.body == graph.body()
    }
}

/// The specification plus the entries that the summaries of the methods of `own` give, or the
/// specification itself when no method can have a summary.
pub(super) fn summarized(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    own: &[ControlFlowGraph],
    project: Option<&ProjectSummaries>,
    reused: Option<&Reused<'_>>,
    fields: &Fields,
) -> TaintSpec {
    derived(spec, methods, &summaries(spec, methods, own, project, reused, fields))
}

/// Like `summarized` for a file that reads the summaries of `project`, with the same result: the
/// entries of the methods the project knows are the project's, read from its shared base, so the
/// file builds the entries of its own methods and of the methods the project does not know alone.
pub(super) fn summarized_shared(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    own: &[ControlFlowGraph],
    project: &ProjectSummaries,
    reused: Option<&Reused<'_>>,
) -> TaintSpec {
    let held = Held::of(methods, project);
    if !held.any && !relevant(spec, methods, own, &Fields::new()) {
        return spec.clone();
    }
    let rounds = Rounds::picking(methods, reused, |index| !held.knows[index]);
    let mut known = BTreeMap::new();
    let mut changed: Option<Changed<'_>> = None;
    for round in 0..MAX_ROUNDS {
        // the first round reads none of the project's summaries, as `computed` starts with none
        let reading = held.spec(spec, methods, &known, project, round > 0);
        let next = summarize(&reading, &rounds, &known, changed.as_ref(), &held.validated, &Fields::new(), None);
        let same = if round == 0 { next.is_empty() && !held.any } else { next == known };
        if same {
            break;
        }
        changed = Some(Changed::picked(&rounds, &known, &next, (round == 0).then_some(&held)));
        known = next;
    }
    held.spec(spec, methods, &known, project, true)
}

/// The summaries of `methods`, empty when no method can have one. With `project`, a method whose
/// summary does not depend on the file takes the project's in every round.
pub(super) fn summaries(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    own: &[ControlFlowGraph],
    project: Option<&ProjectSummaries>,
    reused: Option<&Reused<'_>>,
    fields: &Fields,
) -> BTreeMap<String, MethodSummary> {
    let given = project.is_some_and(|project| methods.iter().any(|(key, method)| method.external && matches!(project.get(key, method), Some(Some(_)))));
    if !given && !relevant(spec, methods, own, fields) {
        return BTreeMap::new();
    }
    computed(spec, methods, project, reused, fields)
}

/// Whether some method has a source or can reach a sink, or the file has one of its own.
fn relevant(spec: &TaintSpec, methods: &BTreeMap<String, LocalMethod>, own: &[ControlFlowGraph], fields: &Fields) -> bool {
    methods
        .values()
        .any(|method| has_source(&method.graph, spec) || may_reach_sink(&method.graph, spec) || fields::method_reads_tainted(method, fields))
        || own
        .iter()
        .any(|graph| has_source(graph, spec) || has_sink(graph, spec))
}

/// The summaries of `methods`, without the shortcut of `summaries` for a file whose methods touch
/// no source or sink: the project computes every summary, since a file that reads one may need
/// it, such as the summary of a validator. A method that reads a field that `fields` holds as
/// tainted in its class reads a source there.
pub(super) fn computed(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    project: Option<&ProjectSummaries>,
    reused: Option<&Reused<'_>>,
    fields: &Fields,
) -> BTreeMap<String, MethodSummary> {
    let fixed = project.map_or_else(|| vec![Fixed::Computed; methods.len()], |project| fixed(methods, project));
    let rounds = Rounds::picking(methods, reused, |index| matches!(fixed[index], Fixed::Computed));
    let given: BTreeMap<String, MethodSummary> = methods
        .keys()
        .zip(&fixed)
        .filter_map(|(key, fixed)| match fixed {
            Fixed::Given(summary) => Some((key.clone(), summary.clone())),
            Fixed::Computed | Fixed::Empty => None,
        })
        .collect();
    rounds_of(spec, &rounds, &given, fields, None, None)
}

/// What the rounds of a run left, one entry per round that changed the summaries.
pub(super) type History = Vec<BTreeMap<String, MethodSummary>>;

/// The methods of the rounds that name each name in a site, by their place among them.
#[derive(Debug, Default)]
pub(super) struct Users(HashMap<String, Vec<usize>>);

impl Users {
    /// The places of the methods that name `name`.
    pub(super) fn of_name(&self, name: &str) -> &[usize] {
        self.0.get(name).map_or(&[], Vec::as_slice)
    }

    pub(super) fn of(rounds: &Rounds<'_>) -> Self {
        let mut users: HashMap<String, Vec<usize>> = HashMap::new();
        for (at, pick) in rounds.picked.iter().enumerate() {
            pick.named.each(|name| match users.get_mut(name) {
                Some(places) => places.push(at),
                None => {
                    users.insert(name.to_owned(), vec![at]);
                }
            });
        }
        Self(users)
    }
}

/// The rounds of an earlier run of the same methods, whose summaries a method takes unless it can
/// differ: it is in `touched` (by its place among the rounds), or it names a method whose summary
/// differed from the earlier run's in the round before.
pub(super) struct Before<'b> {
    pub history: &'b History,
    pub touched: &'b [usize],
    pub users: &'b Users,
}

/// The summaries of the rounds of `spec` over all the methods of `rounds`, starting from `before`
/// where one is given; `record` takes the summaries after each round.
pub(super) fn computed_project(spec: &TaintSpec, rounds: &Rounds<'_>, before: Option<&Before<'_>>, record: Option<&mut History>) -> BTreeMap<String, MethodSummary> {
    rounds_of(spec, rounds, &BTreeMap::new(), &Fields::new(), before, record)
}

/// The summaries `computed` gives for `fields`, given the rounds `history` of a run of the same
/// methods for fewer fields: only a method that reads one of the fields, or names a method whose
/// summary differs from that run's in the round before, is analysed again.
pub(super) fn computed_after(spec: &TaintSpec, rounds: &Rounds<'_>, users: &Users, fields: &Fields, history: &History) -> BTreeMap<String, MethodSummary> {
    let touched: Vec<usize> = rounds.picked.iter().enumerate().filter(|(_, pick)| fields::method_reads_tainted(pick.method, fields)).map(|(at, _)| at).collect();
    rounds_of(spec, rounds, &BTreeMap::new(), fields, Some(&Before { history, touched: &touched, users }), None)
}

fn rounds_of(
    spec: &TaintSpec,
    rounds: &Rounds<'_>,
    given: &BTreeMap<String, MethodSummary>,
    fields: &Fields,
    before: Option<&Before<'_>>,
    mut record: Option<&mut History>,
) -> BTreeMap<String, MethodSummary> {
    let methods = rounds.methods;
    let nothing = BTreeMap::new();
    let mut moved = BTreeSet::new();
    let mut known = BTreeMap::new();
    let mut changed = None;
    for round in 0..MAX_ROUNDS {
        let earlier = before.map(|before| Earlier::of(before, round, &moved, &nothing));
        let summarize_with = |reading: &TaintSpec| summarize(reading, rounds, &known, changed.as_ref(), &BTreeMap::new(), fields, earlier.as_ref());
        let mut next = match &earlier {
            None => summarize_with(&derived(spec, methods, &known)),
            Some(earlier) if earlier.running.is_empty() => earlier.summaries.clone(),
            Some(earlier) => summarize_with(&derived_named(spec, methods, &known, &rounds.names_of(&earlier.running))),
        };
        #[cfg(any(test, feature = "verify-shared"))]
        assert_eq!(next, summarize_with(&derived(spec, methods, &known)), "the entries of the named methods give a round other summaries than every entry");
        next.extend(given.iter().map(|(key, summary)| (key.clone(), summary.clone())));
        if next == known {
            break;
        }
        if let Some(earlier) = &earlier {
            moved = Changed::of_all(methods, earlier.summaries, &next).names;
        }
        changed = Some(Changed::of_all(methods, &known, &next));
        known = next;
        if let Some(record) = record.as_deref_mut() {
            record.push(known.clone());
        }
    }
    known
}

/// The summaries of the round of an earlier run, and the places of the methods whose summary of
/// this round can differ from that run's.
struct Earlier<'e> {
    summaries: &'e BTreeMap<String, MethodSummary>,
    running: BTreeSet<usize>,
}

impl<'e> Earlier<'e> {
    /// What `before` says of the round `round`, when the summaries of the methods named `moved`
    /// differed from its own in the round before.
    fn of(before: &Before<'e>, round: usize, moved: &BTreeSet<String>, nothing: &'e BTreeMap<String, MethodSummary>) -> Self {
        let users = moved.iter().flat_map(|name| before.users.of_name(name));
        Self {
            summaries: before.history.get(round).or_else(|| before.history.last()).unwrap_or(nothing),
            running: before.touched.iter().chain(users).copied().collect(),
        }
    }
}

/// What the project says of a method of the file.
#[derive(Clone)]
enum Fixed {
    /// The file computes the summary: its own method, or one the project does not know.
    Computed,
    /// The project's summary.
    Given(MethodSummary),
    /// The project knows the method has none.
    Empty,
}

/// The project's summary of each method of a related file that the project knows; `Computed` for the
/// file's own methods, whose summaries the file computes.
fn fixed(methods: &BTreeMap<String, LocalMethod>, project: &ProjectSummaries) -> Vec<Fixed> {
    methods
        .iter()
        .map(|(key, method)| match method.external.then(|| project.get(key, method)).flatten() {
            Some(Some(summary)) => Fixed::Given(summary.clone()),
            Some(None) => Fixed::Empty,
            None => Fixed::Computed,
        })
        .collect()
}

/// The methods of a file whose summary the project gives: which they are, the ranks of their
/// entries in the project's base, their names and what they validate.
struct Held<'m> {
    /// For each method, whether the project knows it.
    knows: Vec<bool>,
    /// Whether the project gives a summary to one of them.
    any: bool,
    members: Members,
    names: HashSet<&'m str>,
    /// What the methods with a summary validate, by key; read only when a validated kind is trusted.
    validated: BTreeMap<String, Validated>,
}

impl<'m> Held<'m> {
    fn of(methods: &'m BTreeMap<String, LocalMethod>, project: &ProjectSummaries) -> Self {
        let mut held = Self { knows: Vec::with_capacity(methods.len()), members: Members::of(&project.derived), any: false, names: HashSet::new(), validated: BTreeMap::new() };
        for (key, method) in methods {
            let given = if method.external { project.get(key, method) } else { None };
            held.knows.push(given.is_some());
            let Some(Some(summary)) = given else { continue };
            held.any = true;
            held.names.insert(method.name.as_str());
            if let Some(rank) = project.derived.rank(key) {
                held.members.insert(rank);
            }
            if !summary.validated.is_empty() {
                held.validated.insert(key.clone(), summary.validated.clone());
            }
        }
        held
    }

    /// The specification plus the entries of the summaries `known` of the other methods and, with
    /// `held`, those of the project's summaries of these methods.
    fn spec(&self, spec: &TaintSpec, methods: &BTreeMap<String, LocalMethod>, known: &BTreeMap<String, MethodSummary>, project: &ProjectSummaries, held: bool) -> TaintSpec {
        let members = if held { self.members.clone() } else { Members::of(&project.derived) };
        let mut overlay = Overlay::new(Arc::clone(&project.derived), members);
        for (key, summary) in known {
            if let Some(method) = methods.get(key) {
                overlay.add(key, entries_of(method, summary));
            }
        }
        spec.with_overlay(overlay)
    }
}

/// The names of the methods whose summary differs between two rounds: those a file's methods
/// named, as in the round before, make the methods that name them run again.
struct Changed<'h> {
    names: BTreeSet<String>,
    held: Option<&'h HashSet<&'h str>>,
}

impl<'h> Changed<'h> {
    /// The names of the methods whose summary differs between two rounds.
    fn of_all(methods: &BTreeMap<String, LocalMethod>, before: &BTreeMap<String, MethodSummary>, after: &BTreeMap<String, MethodSummary>) -> Self {
        let names = before
            .keys()
            .chain(after.keys())
            .filter(|key| before.get(*key) != after.get(*key))
            .filter_map(|key| methods.get(key))
            .map(|method| method.name.clone())
            .collect();
        Self { names, held: None }
    }

    /// The names of the picked methods whose summary differs, and, after the first round, those of
    /// the methods the project gives a summary to: they had none before.
    fn picked(rounds: &Rounds<'_>, before: &BTreeMap<String, MethodSummary>, after: &BTreeMap<String, MethodSummary>, held: Option<&'h Held<'_>>) -> Self {
        let names = rounds
            .picked
            .iter()
            .filter(|pick| before.get(pick.key) != after.get(pick.key))
            .map(|pick| pick.method.name.clone())
            .collect();
        Self { names, held: held.map(|held| &held.names) }
    }
}

/// What every round of one file reads about its methods: the reaching definitions of each graph,
/// built once and shared by the rounds and by the graph with a tainted parameter (which has the
/// same accesses), and the method names each graph names in a site.
pub(super) struct Rounds<'m> {
    methods: &'m BTreeMap<String, LocalMethod>,
    /// The methods that the rounds analyse.
    picked: Vec<Pick<'m>>,
    /// See `shared::Reached::cleaning`.
    cleaning: bool,
}

struct Pick<'m> {
    key: &'m String,
    method: &'m LocalMethod,
    reaching: OnceCell<ReachingDefinitions>,
    named: Names<'m>,
}

impl<'m> Rounds<'m> {
    /// The rounds over the methods at the places `keep` accepts. A reached method whose marked graph
    /// has as many sites as its graph had names what it named before, since a mark adds sites and
    /// renames none; its names are read from `reused`.
    pub(super) fn picking(methods: &'m BTreeMap<String, LocalMethod>, reused: Option<&'m Reused<'_>>, keep: impl Fn(usize) -> bool) -> Self {
        let picked = methods
            .iter()
            .enumerate()
            .filter(|(index, _)| keep(*index))
            .map(|(index, (key, method))| {
                let before = reused.and_then(|reused| reused.at[index].map(|at| (reused.facts, at)));
                let named = match before {
                    Some((facts, at)) if facts.sites[at] == site_count(&method.graph) => Names::Reached(&facts.named[at]),
                    _ => Names::Own(named(&method.graph)),
                };
                Pick { key, method, reaching: OnceCell::new(), named }
            })
            .collect();
        Self { methods, picked, cleaning: reused.is_none_or(|reused| reused.cleaning) }
    }

    /// The names that the graphs of the methods at `places` name (see `named`).
    fn names_of(&self, places: &BTreeSet<usize>) -> HashSet<&'m str> {
        places.iter().filter_map(|at| self.picked.get(*at)).flat_map(|pick| named(&pick.method.graph)).collect()
    }

    /// Reads the graph of `method` for the method at each of these places, which names what the
    /// method it replaces names.
    pub(super) fn replace(&mut self, changed: &'m BTreeMap<usize, LocalMethod>) {
        for (at, method) in changed {
            if let Some(pick) = self.picked.get_mut(*at) {
                pick.method = method;
                pick.reaching = OnceCell::new();
            }
        }
    }
}

/// The names a graph names in a site, read from its own graph or from the facts of a reached method.
enum Names<'m> {
    Own(BTreeSet<&'m str>),
    Reached(&'m BTreeSet<String>),
}

impl Names<'_> {
    fn each(&self, mut read: impl FnMut(&str)) {
        match self {
            Self::Own(own) => own.iter().for_each(|name| read(name)),
            Self::Reached(reached) => reached.iter().for_each(|name| read(name)),
        }
    }

    fn any_in(&self, changed: &Changed<'_>) -> bool {
        let names = &changed.names;
        let named = |name: &str| names.contains(name) || changed.held.is_some_and(|held| held.contains(name));
        match self {
            Self::Own(own) => own.iter().any(|name| named(name)),
            Self::Reached(reached) => reached.iter().any(|name| named(name)),
        }
    }
}

/// The names a summary entry of another method can match in a site of `graph`: the name of every
/// site, and the method that a validated use names (`kind:method@index`).
pub(super) fn named(graph: &ControlFlowGraph) -> BTreeSet<&str> {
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

/// The summaries of a round of the picked methods. A method none of whose sites names a method
/// whose summary changed in the round before (`changed`, every method in the first round) reads the
/// same entries as in that round, so it keeps its summary. `fixed` is what the methods the project
/// gives a summary to validate, which `previous` does not hold. With `earlier`, only the methods
/// that can differ from that run are read at all; the others keep its summaries.
fn summarize(
    spec: &TaintSpec,
    rounds: &Rounds<'_>,
    previous: &BTreeMap<String, MethodSummary>,
    changed: Option<&Changed<'_>>,
    fixed: &BTreeMap<String, Validated>,
    fields: &Fields,
    earlier: Option<&Earlier<'_>>,
) -> BTreeMap<String, MethodSummary> {
    let seeded = with_parameter_source(spec);
    let own = spec.without_parameter_sources();
    let own = own.as_ref().unwrap_or(spec);
    let kinds = validating::kinds(spec);
    let validating: BTreeMap<String, Validated> = if kinds.is_empty() {
        BTreeMap::new()
    } else {
        previous
            .iter()
            .map(|(key, summary)| (key.clone(), summary.validated.clone()))
            .chain(fixed.iter().map(|(key, validated)| (key.clone(), validated.clone())))
            .collect()
    };
    let read = |pick: &Pick<'_>| {
        if changed.is_some_and(|names| !pick.named.any_in(names)) {
            return previous.get(pick.key).cloned();
        }
        let validated = validating::of(pick.method, &kinds, rounds.methods, &validating);
        if fields::method_reads_tainted(pick.method, fields) {
            let widened = fields::spec_for(&pick.method.graph, spec, fields);
            let own = fields::spec_for(&pick.method.graph, own, fields);
            of(&own, &with_parameter_source(&widened), validated, pick, rounds.cleaning)
        } else {
            of(own, &seeded, validated, pick, rounds.cleaning)
        }
    };
    let Some(earlier) = earlier else {
        return rounds.picked.iter().filter_map(|pick| read(pick).map(|summary| (pick.key.clone(), summary))).collect();
    };
    let mut next = earlier.summaries.clone();
    for pick in earlier.running.iter().filter_map(|at| rounds.picked.get(*at)) {
        match read(pick) {
            Some(summary) => next.insert(pick.key.clone(), summary),
            None => next.remove(pick.key),
        };
    }
    next
}

/// The summary of one method. `own` has no source that marks every parameter, `seeded` marks each.
fn of(own: &TaintSpec, seeded: &TaintSpec, validated: Validated, pick: &Pick<'_>, cleaning: bool) -> Option<MethodSummary> {
    let Pick { method, reaching, .. } = pick;
    let returned = analysis::returned_reusing(&method.graph, own, reaching);
    let flows = sink_flows(method, seeded, reaching);
    let clean = cleaning && returned.is_none() && flows.is_empty() && clean_result(method, seeded, reaching);
    if returned.is_none() && !clean && flows.is_empty() && validated.is_empty() {
        return None;
    }
    let halves = returned.as_ref().map_or(Halves::Both, |_| halves::of(&method.graph, own, reaching));
    Some(MethodSummary {
        returns_taint: returned.is_some(),
        halves,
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

pub(super) fn with_parameter_source(spec: &TaintSpec) -> TaintSpec {
    spec.with_sources_after([TaintEntry::new(
        FlowSiteKind::Parameter,
        MARK,
        None,
        None,
        Vec::new(),
    )])
}

/// The specification plus a source, sink or sanitizer entry per summarized method and qualifier. The
/// entries are shared, so that a method that reads a tainted field widens the result without copying
/// those of every method of the project.
pub(super) fn derived(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    summaries: &BTreeMap<String, MethodSummary>,
) -> TaintSpec {
    if summaries.is_empty() {
        return spec.clone();
    }
    spec.with_overlay(Overlay::whole(derived_base(methods, summaries)))
}

/// `derived` with the entries of the methods named `names` alone. An entry of a summary matches
/// a site only by the name of its method, or by that of a validated use, which names it (see
/// `named`): a graph whose sites name `names` reads the same from this as from every entry.
fn derived_named(spec: &TaintSpec, methods: &BTreeMap<String, LocalMethod>, summaries: &BTreeMap<String, MethodSummary>, names: &HashSet<&str>) -> TaintSpec {
    let given = methods
        .iter()
        .filter(|(_, method)| names.contains(method.name.as_str()))
        .filter_map(|(key, method)| Some((key.clone(), entries_of(method, summaries.get(key)?))));
    spec.with_overlay(Overlay::whole(DerivedBase::of(given)))
}

/// The sink entries that the calls of `method` match, one for each qualifier, when parameters of
/// it reach a sink.
pub(super) fn sink_entries(method: &LocalMethod, summary: &MethodSummary) -> Vec<TaintEntry> {
    let [_, sinks, _] = entries_of(method, summary);
    sinks
}

/// The entries of the summaries of `methods`, for the files of a project to share.
pub(super) fn derived_base(methods: &BTreeMap<String, LocalMethod>, summaries: &BTreeMap<String, MethodSummary>) -> DerivedBase {
    DerivedBase::of(methods.iter().filter_map(|(key, method)| Some((key.clone(), entries_of(method, summaries.get(key)?)))))
}

/// The source, sink and sanitizer entries that the summary of a method gives, per qualifier.
fn entries_of(method: &LocalMethod, summary: &MethodSummary) -> Given {
    let mut given = Given::default();
    let [sources, sinks, sanitizers] = &mut given;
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
            sources.push(call(Vec::new()).assuming(summary.return_assumptions.clone()).of_halves(summary.halves));
        }
        if summary.clean_result {
            sanitizers.push(call(Vec::new()));
        }
        if !summary.sink_parameters.is_empty() {
            let arguments = summary.sink_parameters.iter().copied().collect();
            sinks.push(call(arguments).assuming(summary.sink_assumptions.clone()));
        }
        for (what, parameters) in &summary.validated {
            for index in parameters {
                sanitizers.push(validating::use_entry(method, receiver.clone(), &qualifier, what, *index));
            }
        }
    }
    given
}

#[cfg(test)]
mod tests {
    use super::super::file::tests::file;
    use super::super::shared::FileShared;
    use super::super::typed_calls;
    use super::super::test_graphs::{call, graph};
    use super::*;
    use ward_analysis_api::domain::ir::FlowSite;

    fn names(rounds: &Rounds<'_>) -> Vec<BTreeSet<String>> {
        rounds
            .picked
            .iter()
            .map(|pick| match &pick.named {
                Names::Own(own) => own.iter().map(|name| (*name).to_owned()).collect(),
                Names::Reached(reached) => (*reached).clone(),
            })
            .collect()
    }

    #[test]
    fn the_rounds_read_the_names_of_each_marked_graph_whether_or_not_they_reuse_them() {
        let (own, related) = file();
        let shared = FileShared::default();
        let reach = shared.reach(&own, &related);
        let mut methods = reach.clone();
        let reused = Reused::new(shared.reached(&own, &related), &methods);
        let typing = typed_calls::typing(reach, Some(&reused));
        let typed = typed_calls::apply(&methods["Shop#relay/1"].graph, &typing).into_owned();
        assert_ne!(site_count(&typed), site_count(&methods["Shop#relay/1"].graph), "the mark adds a content type site");
        methods.get_mut("Shop#relay/1").unwrap().graph = typed;
        assert_eq!(names(&Rounds::picking(&methods, Some(&reused), |_| true)), names(&Rounds::picking(&methods, None, |_| true)));
    }

    #[test]
    fn the_entries_of_the_named_methods_match_a_site_as_every_entry_does() {
        let graphs = ["pkg:Api#read(0)", "pkg:Api#vet(1)", "pkg:Api#other(0)"].map(|body| graph(body, Vec::new()));
        let methods: BTreeMap<String, LocalMethod> = graphs.iter().filter_map(LocalMethod::parse).map(|method| (method.key(), method)).collect();
        let summary = |returns_taint, validated: Validated| MethodSummary { returns_taint, halves: Halves::Both, sink_parameters: BTreeSet::new(), clean_result: false, validated, return_assumptions: Vec::new(), sink_assumptions: Vec::new() };
        let summaries = BTreeMap::from([
            ("read/0".to_owned(), summary(true, Validated::new())),
            ("vet/1".to_owned(), summary(false, BTreeMap::from([("host".to_owned(), BTreeSet::from([0]))]))),
            ("other/0".to_owned(), summary(true, Validated::new())),
        ]);
        let every = derived(&TaintSpec::default(), &methods, &summaries);
        let used = FlowSite { kind: FlowSiteKind::Validated, ..call("host:vet@0") };
        assert!(every.first(Entries::Sources, &call("read")).is_some() && every.first(Entries::Sanitizers, &used).is_some(), "both sites match");
        for site in [call("read"), used] {
            let calling = graph("caller#run(0)", vec![site.clone()]);
            let narrow = derived_named(&TaintSpec::default(), &methods, &summaries, &named(&calling).into_iter().collect());
            for entries in [Entries::Sources, Entries::Sanitizers] {
                let found = |spec: &TaintSpec| format!("{:?}", spec.matching(entries, &site).collect::<Vec<_>>());
                assert_eq!(found(&narrow), found(&every), "{}", site.name);
            }
            assert!(narrow.stored() < every.stored(), "only the named method gives entries");
        }
    }
}
