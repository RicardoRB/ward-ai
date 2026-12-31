//! The project-wide pass of one specification, from the parts that the rules of a project share
//! (see `project_shared`). A method takes the shared summary of a round unless the specification
//! can give it another one: an entry matches one of its sites, or changes how it is marked, its
//! returns validate a kind that the specification trusts, it reads a tainted field, or it names a
//! method whose summary differed in the round before.

use super::callers::{self, Callers};
use super::fields::{self, Fields};
use super::file::{Marker, ProjectAnalysis};
use super::local::LocalMethod;
use super::member_lookups::Lookups;
use super::overlay::{DerivedBase, Overlay};
use super::project_shared::{GraphParts, Place, Places, ProjectShared};
use super::shared::Reused;
use super::stored_rounds::Pass;
use super::spec::{TaintSpec, baseline};
use super::summary::{Before, History, MethodSummary, Rounds, computed_after, computed_project, derived_base};
use super::unfollowed::{self, Unfollowed};
use super::{bound_getters, validating};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind};

mod candidates;

use candidates::Candidates;

/// What a specification changes of graphs marked for no rule, by their place in `Places`.
#[derive(Default)]
struct Touched {
    /// The graphs whose summary can differ.
    units: BTreeSet<usize>,
    /// The graphs that the specification marks otherwise.
    marked: BTreeMap<usize, ControlFlowGraph>,
}

/// What `spec` changes of the graphs of `places`, whose marked graph `shared_at` gives, whose
/// graph as it was is the one of `shared` at `position` and whose sites `read_at` gives as the
/// marked graph has them for a match.
fn touched<'g>(shared: &'g ProjectShared, spec: &TaintSpec, flows: bool, places: &Places, shared_at: impl Fn(usize) -> Cow<'g, ControlFlowGraph>, read_at: impl Fn(usize) -> Cow<'g, ControlFlowGraph>, position: impl Fn(usize) -> usize) -> Touched {
    let mut found = Touched::default();
    let mut followed: BTreeMap<usize, Vec<Place>> = BTreeMap::new();
    for place in matched(spec, places, &read_at) {
        found.units.insert(place.unit);
        if place.unfollowed {
            followed.entry(place.unit).or_default().push(place);
        }
    }
    found.marked = followed.into_iter().map(|(unit, calls)| (unit, without_marks(&shared_at(unit), &calls))).collect();
    if !validating::kinds(spec).is_empty() {
        found.units.extend(&places.validating);
    }
    if !places.checked.is_empty() {
        marking(shared.parts(), spec, flows, |marker| {
            for &unit in &places.checked {
                let marked = marker.mark(&shared.parts().graphs()[position(unit)]);
                if marked == *shared_at(unit) {
                    found.marked.remove(&unit);
                } else {
                    found.units.insert(unit);
                    found.marked.insert(unit, marked);
                }
            }
        });
    }
    found
}

/// Reads the marks of `spec` over the graphs of `shared`, as they are for that specification; with
/// `flows`, every graph is a graph of the project's own for them.
pub(super) fn marking<T>(shared: &GraphParts, spec: &TaintSpec, flows: bool, read: impl FnOnce(&Marker<'_>) -> T) -> T {
    let (reach, related) = (shared.reach(), shared.related());
    let reused = Reused { facts: shared.facts(), at: (0..reach.len()).map(Some).collect(), cleaning: true };
    let own: &[ControlFlowGraph] = if flows { shared.graphs() } else { &[] };
    let unfollowed = Unfollowed::over(shared.declared(), &shared.facts().followed, spec);
    let lookups = Lookups::over(reach, own, &related, spec);
    read(&Marker::new(unfollowed, reach, Some(&reused), Some(lookups)))
}

/// The places of the sites that an entry of `spec` matches. The source that marks every parameter
/// does not count when it is the one that the shared rounds run with.
fn matched<'g>(spec: &TaintSpec, places: &Places, graph_at: &impl Fn(usize) -> Cow<'g, ControlFlowGraph>) -> Vec<Place> {
    let own = spec.has_plain_parameter_sources().then(|| spec.without_parameter_sources()).flatten();
    let spec = own.as_ref().unwrap_or(spec);
    let mut candidates = Candidates::new();
    let lists = [&spec.sources, &spec.sinks, &spec.sanitizers, &spec.propagators];
    lists.into_iter().flatten().for_each(|entry| candidates::add(entry, places, &mut candidates));
    // a graph is marked once, however many of its sites are candidates
    let mut read: BTreeMap<usize, Cow<'g, ControlFlowGraph>> = BTreeMap::new();
    let mut matches = |place: &&Place| {
        let graph = read.entry(place.unit).or_insert_with(|| graph_at(place.unit));
        let site = graph.blocks().get(place.block).and_then(|block| block.sites.get(place.site));
        site.is_some_and(|site| spec.matches_any(site))
    };
    candidates.into_values().flatten().filter(|place| matches(place)).copied().collect()
}

/// `graph` without the marks that say that the calls at `calls` are not followed.
fn without_marks(graph: &ControlFlowGraph, calls: &[Place]) -> ControlFlowGraph {
    let mut blocks: Vec<BasicBlock> = graph.blocks().to_vec();
    for place in calls {
        if let Some(site) = blocks.get_mut(place.block).and_then(|block| block.sites.get_mut(place.site)) {
            followed(site);
        }
    }
    ControlFlowGraph::new(graph.body(), graph.span(), blocks, graph.entry(), graph.exit()).unwrap_or_else(|_| graph.clone())
}

fn followed(site: &mut FlowSite) {
    if site.kind == FlowSiteKind::Call {
        site.annotations.retain(|note| note != unfollowed::MARK);
    }
}

/// What the rounds of one specification over the reached methods give.
struct Summarized<'a> {
    spec: &'a TaintSpec,
    summaries: BTreeMap<String, MethodSummary>,
    fields: Fields,
    readers: BTreeSet<String>,
    callers: Callers,
    /// The entries that `summaries` give, when the pass has built them.
    derived: Option<Arc<DerivedBase>>,
}

/// The project-wide pass of `declared` over the graphs of `shared`; with `flows`, also the fields
/// and callers (see `callers`).
pub(super) fn analysis(shared: &ProjectShared, declared: &TaintSpec, flows: bool, pass: Option<Pass<'_, '_>>) -> ProjectAnalysis {
    let spec = &bound_getters::extended(declared, || shared.parts().bound());
    let methods = shared.methods();
    let held = |unit: usize| Cow::Borrowed(&methods.graphs[unit]);
    let found = touched(shared, spec, flows, &methods.places, held, held, |unit| methods.positions[unit]);
    let changed: BTreeMap<usize, LocalMethod> = methods
        .methods
        .values()
        .enumerate()
        .filter_map(|(at, method)| found.marked.get(&at).map(|graph| (at, LocalMethod { graph: graph.clone(), ..method.clone() })))
        .collect();
    let reused = methods.reused();
    let mut rounds = Rounds::picking(&methods.methods, Some(&reused), |_| true);
    rounds.replace(&changed);
    // the rule's own rounds of the last full run, else the rounds with no entry that the rules share
    let stored = pass.filter(|pass| !pass.store.write).and_then(|pass| pass.read(shared, spec, flows, &changed));
    let touched_units: Vec<usize> = found.units.into_iter().collect();
    let before = match &stored {
        Some(earlier) => Before { history: &earlier.history, touched: &earlier.touched, users: &methods.users },
        None => Before { history: shared.history(spec.without_parameter_sources().is_some()), touched: &touched_units, users: &methods.users },
    };
    let writing = pass.filter(|pass| pass.store.write);
    let mut history = History::new();
    let summaries = computed_project(spec, &rounds, Some(&before), (flows || writing.is_some()).then_some(&mut history));
    if let Some(pass) = writing {
        pass.write(shared, spec, flows, &changed, &history);
    }
    let mut result = Summarized { spec, summaries, fields: Fields::new(), readers: BTreeSet::new(), callers: Callers::new(), derived: None };
    if flows {
        follow(shared, &rounds, &changed, &history, &mut result);
    }
    let Summarized { summaries, fields, readers, callers, derived, .. } = result;
    let derived = derived.unwrap_or_else(|| Arc::new(derived_base(&methods.methods, &summaries)));
    ProjectAnalysis { bodies: shared.parts().bodies(), summaries, derived, fields, readers, callers, ambiguous: shared.parts().ambiguous() }
}

/// The fields that the project's classes store tainted values into, the summaries again with them,
/// the methods that read one and what callers pass to each method.
fn follow(shared: &ProjectShared, rounds: &Rounds<'_>, changed: &BTreeMap<usize, LocalMethod>, history: &History, result: &mut Summarized<'_>) {
    marking(shared.parts(), &baseline(false), true, |marker| {
        let (methods, every, graphs) = (shared.methods(), shared.every(), shared.parts().graphs());
        // a graph that the marks leave as it is is not marked again
        let mark = |at: usize| if every.is_unmarked(at) { Cow::Borrowed(&graphs[at]) } else { Cow::Owned(marker.mark(&graphs[at])) };
        let read = |at: usize| if every.matches_as_marked(at) { Cow::Borrowed(&graphs[at]) } else { mark(at) };
        let rest = touched(shared, result.spec, true, &every.places, |unit| mark(every.rest[unit]), |unit| read(every.rest[unit]), |unit| every.rest[unit]);
        // the graphs of the rule that are held; every other one is marked where it is read
        let mut held: HashMap<usize, &ControlFlowGraph> = methods.positions.iter().copied().zip(&methods.graphs).collect();
        held.extend(rest.marked.iter().map(|(unit, graph)| (every.rest[*unit], graph)));
        held.extend(changed.iter().map(|(at, method)| (methods.positions[*at], &method.graph)));
        let own = |at: usize| held.get(&at).map_or_else(|| mark(at), |graph| Cow::Borrowed(*graph));
        // the graphs that the rule marks otherwise: the places of their sites are not those of `shared`
        let marked_here = rest.marked.keys().map(|unit| every.rest[*unit]);
        let marked_here: BTreeSet<usize> = marked_here.chain(changed.keys().map(|at| methods.positions[*at])).collect();
        follow_over(shared, own, &marked_here, rounds, changed, history, result);
    });
}

/// `follow` over the graphs of the rule, which `own` gives by their place; those at `marked_here`
/// are marked otherwise than for no rule.
fn follow_over<'g>(shared: &ProjectShared, own: impl Fn(usize) -> Cow<'g, ControlFlowGraph>, marked_here: &BTreeSet<usize>, rounds: &Rounds<'_>, changed: &BTreeMap<usize, LocalMethod>, history: &History, result: &mut Summarized<'_>) {
    let methods = shared.methods();
    let spec = result.spec;
    // the entries of the summaries, built once for each set of them
    let entries_of = |summaries: &BTreeMap<String, MethodSummary>| {
        let base = Arc::new(derived_base(&methods.methods, summaries));
        (spec.with_overlay(Overlay::whole(Arc::clone(&base))), base)
    };
    let seeded = |effective: &TaintSpec, known: Fields| {
        let writers = shared.writers();
        let sourced = candidates::with_source(shared, effective, marked_here);
        #[cfg(any(test, feature = "verify-shared"))]
        candidates::verify(&own, writers.places(), &sourced, effective, &Fields::new());
        writers.seeded(&own, |at| sourced.contains(&at), effective, known)
    };
    let (mut effective, mut base) = entries_of(&result.summaries);
    let mut fields = seeded(&effective, Fields::new());
    let reads = |method: &LocalMethod, fields: &Fields| fields::method_reads_tainted(method, fields);
    if methods.methods.values().any(|method| reads(method, &fields)) {
        result.summaries = computed_after(spec, rounds, &methods.users, &fields, history);
        (effective, base) = entries_of(&result.summaries);
        fields = seeded(&effective, fields);
    }
    result.readers = methods.methods.values().filter(|method| reads(method, &fields)).map(|method| method.name.clone()).collect();
    result.derived = Some(base);
    let run_spec = if fields.is_empty() { effective } else { fields::with_statics(&effective, &fields) };
    let by_key: BTreeMap<&str, &LocalMethod> = changed.values().filter_map(|method| methods.methods.get_key_value(&method.key()).map(|(key, _)| (key.as_str(), method))).collect();
    // worked out only when some method has a sink to be called for
    let sourced = std::iter::once_with(|| {
        let sourced = candidates::with_source(shared, &fields::of_every_class(&run_spec, &fields), marked_here);
        #[cfg(any(test, feature = "verify-shared"))]
        candidates::verify(&own, 0..shared.parts().graphs().len(), &sourced, &run_spec, &fields);
        sourced
    });
    result.callers = callers::of(sourced.flatten().map(&own), &methods.methods, &by_key, &result.summaries, &run_spec, &fields);
    result.fields = fields;
}

#[cfg(test)]
mod tests;
