//! Which graphs of a project can hold a site that an entry matches, read from the places of the
//! sites that the rules share (see `ProjectShared`), so that a pass reads those graphs alone. The
//! places are of the graphs marked for no rule; a graph that a rule marks otherwise is always read.

use super::super::entry::TaintEntry;
use super::super::project_shared::{Place, Places, ProjectShared};
use super::super::spec::TaintSpec;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::FlowSiteKind;

#[cfg(any(test, feature = "verify-shared"))]
use super::super::fields::{self, Fields};
#[cfg(any(test, feature = "verify-shared"))]
use super::super::spans::has_source;
#[cfg(any(test, feature = "verify-shared"))]
use std::borrow::Cow;
#[cfg(any(test, feature = "verify-shared"))]
use ward_analysis_api::domain::ir::ControlFlowGraph;

/// The places that may hold a site that an entry matches, each list of them once: by the kind and
/// name of the list, `None` for the annotations.
pub(super) type Candidates<'p> = BTreeMap<(Option<FlowSiteKind>, &'p str), &'p [Place]>;

/// Adds the lists of `places` that hold every site that `entry` matches. The match has no wildcard
/// arm, so that a new kind of site says here which list its entries read.
pub(super) fn add<'p>(entry: &TaintEntry, places: &'p Places, candidates: &mut Candidates<'p>) {
    match entry.kind {
        // a parameter entry names an annotation of the parameter, not the parameter
        FlowSiteKind::Parameter => {
            if let Some((annotation, found)) = places.annotated.get_key_value(&entry.name) {
                candidates.insert((None, annotation), found);
            }
        }
        // a pattern, or nothing, decides, so every site of the kind may match
        FlowSiteKind::StringBuild | FlowSiteKind::Literal => add_named(entry.kind, places, "", candidates),
        FlowSiteKind::Call | FlowSiteKind::MemberRead | FlowSiteKind::MemberWrite | FlowSiteKind::QueryPart | FlowSiteKind::ContentType | FlowSiteKind::Validated => {
            if entry.matches_by_name() {
                let found = places.named.get(&entry.kind).and_then(|names| names.get_key_value(&entry.name));
                candidates.extend(found.map(|(name, found)| ((Some(entry.kind), name.as_str()), found.as_slice())));
            } else {
                add_named(entry.kind, places, entry.name.trim_end_matches('*'), candidates);
            }
        }
    }
}

/// Adds the sites of `kind` whose name starts with `prefix`.
fn add_named<'p>(kind: FlowSiteKind, places: &'p Places, prefix: &str, candidates: &mut Candidates<'p>) {
    let Some(names) = places.named.get(&kind) else { return };
    let starting = names.range(prefix.to_owned()..).take_while(|(name, _)| name.starts_with(prefix));
    candidates.extend(starting.map(|(name, found)| ((Some(kind), name.as_str()), found.as_slice())));
}

/// The places, among the graphs of the project and ascending, of the graphs that may have a source
/// of `spec`: those where a source entry may match a site, and those at `marked_here`.
pub(super) fn with_source(shared: &ProjectShared, spec: &TaintSpec, marked_here: &BTreeSet<usize>) -> BTreeSet<usize> {
    let (methods, every) = (shared.methods(), shared.every());
    let mut found = marked_here.clone();
    for (places, positions) in [(&methods.places, &methods.positions), (&every.places, &every.rest)] {
        let mut candidates = Candidates::new();
        spec.all_sources().for_each(|entry| add(entry, places, &mut candidates));
        found.extend(candidates.into_values().flatten().map(|place| positions[place.unit]));
    }
    found
}

/// Verify mode: panics, naming the graph, when a graph of `every` that is not in `read` has a
/// source of `spec` or of the tainted `fields` of its class.
#[cfg(any(test, feature = "verify-shared"))]
pub(super) fn verify<'g>(own: &impl Fn(usize) -> Cow<'g, ControlFlowGraph>, every: impl Iterator<Item = usize>, read: &BTreeSet<usize>, spec: &TaintSpec, fields: &Fields) {
    for at in every.filter(|at| !read.contains(at)) {
        let graph = own(at);
        assert!(!has_source(&graph, &fields::spec_for(&graph, spec, fields)), "the graph {} is left out but has a source", graph.body());
    }
}
