//! What the project-wide pass of the taint rules reads that no specification changes, so the rules
//! that read the same graphs make it once. Each part is built when a rule first reads it, from the
//! graphs alone: the methods that a call reaches, their graphs marked for no rule, the places of
//! the sites of those graphs, and the rounds of summaries with no entry but, for the rules that
//! have it, the source that marks every parameter. A rule then analyses only what its own entries
//! touch (see `project_rule`).

use super::catalog::GraphCatalog;
use super::fields::Writers;
use super::file::{Reading, by_key, call_keys, marked, reach_through};
use super::local::LocalMethod;
use super::member_lookups;
use super::shared::{ExternalIndex, Externals, ReachFacts, Reused, site_count};
use super::project_rule::marking;
use super::spec::baseline;
use super::stored_rounds::Kept;
use super::summary::{History, MethodBody, Rounds, Users, computed_project, named};
use super::unfollowed::{self, Declared};
use super::{bound_getters, validating};
use crate::domain::flow::RelatedGraphs;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowName, FlowSite, FlowSiteKind};

/// The parts of the project-wide pass over one set of graphs.
#[derive(Debug)]
pub struct ProjectShared {
    parts: GraphParts,
    methods: OnceLock<MarkedMethods>,
    every: OnceLock<EveryGraph>,
    writers: OnceLock<Writers>,
    /// Without and with the source that marks every parameter.
    histories: [OnceLock<History>; 2],
    /// What `stored_rounds` reads and writes of these graphs.
    kept: Kept,
}

/// The graphs and what they say before any mark.
#[derive(Debug)]
pub(super) struct GraphParts {
    graphs: Arc<[ControlFlowGraph]>,
    catalog: Arc<GraphCatalog>,
    index: OnceLock<ExternalIndex>,
    reach: OnceLock<BTreeMap<String, LocalMethod>>,
    facts: OnceLock<ReachFacts>,
    bodies: OnceLock<Arc<HashMap<String, MethodBody>>>,
    bound: OnceLock<BTreeMap<String, BTreeSet<String>>>,
    declared: OnceLock<Declared>,
}

/// The reached methods with their graphs marked for no rule.
#[derive(Debug)]
pub(super) struct MarkedMethods {
    pub(super) methods: BTreeMap<String, LocalMethod>,
    /// The graph of each method, in key order.
    pub(super) graphs: Vec<ControlFlowGraph>,
    /// The place among the project's graphs of the graph of each method, in key order.
    pub(super) positions: Vec<usize>,
    /// The facts of the reached methods, with the names and sites of their marked graphs.
    facts: ReachFacts,
    pub(super) places: Places,
    pub(super) users: Users,
}

impl MarkedMethods {
    /// The facts of every method, for the rounds to read their names from.
    pub(super) fn reused(&self) -> Reused<'_> {
        Reused { facts: &self.facts, at: (0..self.positions.len()).map(Some).collect(), cleaning: true }
    }
}

/// The graphs that are no reached method's, for the rules that follow flows. Their forms marked for
/// no rule are not held: that is a second copy of nearly every graph of a project (#1395), so a rule
/// marks each where it reads it.
#[derive(Debug)]
pub(super) struct EveryGraph {
    /// The places of the graphs that are no reached method's.
    pub(super) rest: Vec<usize>,
    /// The places of the sites of the marked graphs of `rest`, by their place in it.
    pub(super) places: Places,
    /// What the marks for no rule change of each graph of the project, by its place.
    changes: Vec<Change>,
}

/// What the marks for no rule change of a graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    /// Nothing: the marked graph is the graph.
    Nothing,
    /// Only calls say that they are not followed, which no entry matches them by.
    Unfollowed,
    /// Something else.
    Other,
}

impl Change {
    fn of(marked: &ControlFlowGraph, original: &ControlFlowGraph) -> Self {
        if marked == original {
            Self::Nothing
        } else if only_unfollowed(marked, original) {
            Self::Unfollowed
        } else {
            Self::Other
        }
    }
}

impl EveryGraph {
    /// Whether the marks for no rule leave the graph at `at` of the project as it is.
    pub(super) fn is_unmarked(&self, at: usize) -> bool {
        self.changes.get(at) == Some(&Change::Nothing)
    }

    /// Whether an entry matches the same sites of the graph at `at` of the project as of its marked
    /// graph.
    pub(super) fn matches_as_marked(&self, at: usize) -> bool {
        self.changes.get(at).is_some_and(|change| *change != Change::Other)
    }
}

/// Whether `marked` is `original` with nothing but calls marked as not followed.
fn only_unfollowed(marked: &ControlFlowGraph, original: &ControlFlowGraph) -> bool {
    let same_site = |marked: &FlowSite, original: &FlowSite| {
        let FlowSite { kind, name, qualifier, receiver_type, annotations, arguments, span } = marked;
        (kind, name, qualifier, receiver_type, arguments, span) == (&original.kind, &original.name, &original.qualifier, &original.receiver_type, &original.arguments, &original.span)
            && annotations.iter().filter(|note| *note != unfollowed::MARK).eq(original.annotations.iter())
    };
    let same_block = |(marked, original): (&BasicBlock, &BasicBlock)| {
        (marked.id, &marked.nodes, &marked.successors, &marked.accesses) == (original.id, &original.nodes, &original.successors, &original.accesses)
            && marked.sites.len() == original.sites.len()
            && marked.sites.iter().zip(&original.sites).all(|(marked, original)| same_site(marked, original))
    };
    (marked.body(), marked.span(), marked.entry(), marked.exit(), marked.blocks().len()) == (original.body(), original.span(), original.entry(), original.exit(), original.blocks().len())
        && marked.blocks().iter().zip(original.blocks()).all(same_block)
}

/// Where a site is: its graph among those of its `Places`, its block and its place in the block.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    pub(super) unit: usize,
    pub(super) block: usize,
    pub(super) site: usize,
    /// Whether the marks for no rule say that the call is not followed; an entry of a rule that
    /// matches it takes that back.
    pub(super) unfollowed: bool,
}

/// The sites of marked graphs by what an entry matches them by.
#[derive(Debug, Default)]
pub(super) struct Places {
    /// By kind and name.
    pub(super) named: BTreeMap<FlowSiteKind, BTreeMap<String, Vec<Place>>>,
    /// The parameters by annotation.
    pub(super) annotated: BTreeMap<String, Vec<Place>>,
    /// The graphs with a return that validates a parameter.
    pub(super) validating: Vec<usize>,
    /// The graphs with a check that a membership or a listing may vouch for, whose proof reads the
    /// specification.
    pub(super) checked: Vec<usize>,
}

impl Places {
    /// The places in graphs given as marked for no rule and as they were.
    fn of<'g>(graphs: impl Iterator<Item = (&'g ControlFlowGraph, &'g ControlFlowGraph)>) -> Self {
        let mut places = Self::default();
        for (unit, (marked, original)) in graphs.enumerate() {
            places.add(unit, marked, original);
        }
        places
    }

    fn add(&mut self, unit: usize, marked: &ControlFlowGraph, original: &ControlFlowGraph) {
        if member_lookups::reads_whole_bodies(std::slice::from_ref(marked)) {
            self.checked.push(unit);
        }
        let marks = |annotations: &[FlowName]| annotations.iter().any(|note| note == unfollowed::MARK);
        for (block, content) in marked.blocks().iter().enumerate() {
            for (site, found) in content.sites.iter().enumerate() {
                let before = original.blocks().get(block).and_then(|content| content.sites.get(site));
                let unfollowed = marks(&found.annotations) && !before.is_some_and(|before| marks(&before.annotations));
                let place = Place { unit, block, site, unfollowed };
                let names = self.named.entry(found.kind).or_default();
                match names.get_mut(found.name.as_str()) {
                    Some(places) => places.push(place),
                    None => {
                        names.insert(found.name.to_string(), vec![place]);
                    }
                }
                if found.kind == FlowSiteKind::Parameter {
                    found.annotations.iter().for_each(|annotation| self.annotated.entry(annotation.to_string()).or_default().push(place));
                }
                if found.name == validating::RETURN && self.validating.last() != Some(&unit) {
                    self.validating.push(unit);
                }
            }
        }
    }
}

impl GraphParts {
    fn new(graphs: Arc<[ControlFlowGraph]>, catalog: Arc<GraphCatalog>) -> Self {
        Self { graphs, catalog, index: OnceLock::new(), reach: OnceLock::new(), facts: OnceLock::new(), bodies: OnceLock::new(), bound: OnceLock::new(), declared: OnceLock::new() }
    }

    /// The graphs these parts are of.
    pub(super) fn graphs(&self) -> &[ControlFlowGraph] {
        &self.graphs
    }

    fn index(&self) -> &ExternalIndex {
        self.index.get_or_init(|| ExternalIndex::of(self.graphs.iter(), Some(&self.catalog)))
    }

    /// The names of the methods whose key two or more graphs declare.
    pub(super) fn ambiguous(&self) -> HashSet<String> {
        self.index().ambiguous().map(str::to_owned).collect()
    }

    /// The methods that a call of the graphs reaches, before any mark.
    pub(super) fn reach(&self) -> &BTreeMap<String, LocalMethod> {
        self.reach.get_or_init(|| by_key(reach_through(self.index(), |at| &self.graphs[at], &(0..0), call_keys(&self.graphs), &[], Some(&self.catalog))))
    }

    pub(super) fn facts(&self) -> &ReachFacts {
        self.facts.get_or_init(|| ReachFacts::of(self.reach(), Some(&self.catalog)))
    }

    /// Where the body of each reached method is.
    pub(super) fn bodies(&self) -> Arc<HashMap<String, MethodBody>> {
        Arc::clone(self.bodies.get_or_init(|| MethodBody::of_all(self.reach())))
    }

    /// The annotated parameter types of the graphs, by annotation.
    pub(super) fn bound(&self) -> &BTreeMap<String, BTreeSet<String>> {
        self.bound.get_or_init(|| bound_getters::types_of(self.graphs.iter()))
    }

    pub(super) fn declared(&self) -> &Declared {
        self.declared.get_or_init(|| Declared::of(self.graphs.iter(), Some(&self.catalog)))
    }

    /// Every graph as a related graph of no file.
    pub(super) fn related(&self) -> RelatedGraphs {
        RelatedGraphs::around(Arc::clone(&self.graphs), 0..0)
    }
}

impl ProjectShared {
    /// The shared parts of `graphs`, whose facts `catalog` holds.
    #[must_use]
    pub fn new(graphs: Arc<[ControlFlowGraph]>, catalog: Arc<GraphCatalog>) -> Self {
        Self { parts: GraphParts::new(graphs, catalog), methods: OnceLock::new(), every: OnceLock::new(), writers: OnceLock::new(), histories: [OnceLock::new(), OnceLock::new()], kept: Kept::default() }
    }

    /// The shared parts of `graphs`, with a catalog of their own.
    #[must_use]
    pub fn of(graphs: Vec<ControlFlowGraph>) -> Self {
        let catalog = Arc::new(GraphCatalog::of(&graphs));
        Self::new(graphs.into(), catalog)
    }

    pub(super) fn kept(&self) -> &Kept {
        &self.kept
    }

    /// What the graphs say before any mark.
    pub(super) fn parts(&self) -> &GraphParts {
        &self.parts
    }

    /// The reached methods marked for no rule.
    pub(super) fn methods(&self) -> &MarkedMethods {
        self.methods.get_or_init(|| {
            let parts = &self.parts;
            let (_, methods) = marked(&[], &parts.related(), parts.declared(), parts.reach().clone(), &baseline(false), true, &Reading::Project);
            let graphs: Vec<ControlFlowGraph> = methods.values().map(|method| method.graph.clone()).collect();
            let positions: Vec<usize> = methods.keys().filter_map(|key| parts.index().unique(key, &(0..0))).collect();
            let mut facts = ReachFacts { named: parts.facts().named.clone(), sites: parts.facts().sites.clone(), ..ReachFacts::default() };
            for (at, graph) in graphs.iter().enumerate() {
                if facts.sites[at] != site_count(graph) {
                    facts.sites[at] = site_count(graph);
                    facts.named[at] = Arc::new(named(graph).into_iter().map(str::to_owned).collect());
                }
            }
            let places = Places::of(graphs.iter().zip(positions.iter().map(|at| &parts.graphs[*at])));
            let reused = Reused { facts: &facts, at: (0..positions.len()).map(Some).collect(), cleaning: true };
            let users = Users::of(&Rounds::picking(&methods, Some(&reused), |_| true));
            log::debug!("event=taint-project-shared graphs={} methods={}", parts.graphs.len(), methods.len());
            MarkedMethods { methods, graphs, positions, facts, places, users }
        })
    }

    /// The graphs that are no reached method's, with the places of their sites.
    pub(super) fn every(&self) -> &EveryGraph {
        self.every.get_or_init(|| {
            let parts = &self.parts;
            let mut of_method = vec![false; parts.graphs.len()];
            self.methods().positions.iter().for_each(|at| of_method[*at] = true);
            let rest: Vec<usize> = (0..of_method.len()).filter(|at| !of_method[*at]).collect();
            let mut places = Places::default();
            let mut changes = vec![Change::Other; parts.graphs.len()];
            marking(parts, &baseline(false), true, |marker| {
                for (unit, at) in rest.iter().enumerate() {
                    let marked = marker.mark(&parts.graphs[*at]);
                    places.add(unit, &marked, &parts.graphs[*at]);
                    changes[*at] = Change::of(&marked, &parts.graphs[*at]);
                }
            });
            let of = |wanted: Change| rest.iter().filter(|at| changes[**at] == wanted).count();
            log::debug!("event=taint-project-shared rest={} unchanged={} unfollowed={}", rest.len(), of(Change::Nothing), of(Change::Unfollowed));
            EveryGraph { rest, places, changes }
        })
    }

    /// The graphs that write a field; a mark adds and removes no field write.
    pub(super) fn writers(&self) -> &Writers {
        self.writers.get_or_init(|| Writers::of(&self.parts.graphs, true))
    }

    /// The summaries after each round of the reached methods with no entry but, with `parameters`,
    /// the source that marks every parameter.
    pub(super) fn history(&self, parameters: bool) -> &History {
        self.histories[usize::from(parameters)].get_or_init(|| {
            let methods = self.methods();
            let reused = methods.reused();
            let rounds = Rounds::picking(&methods.methods, Some(&reused), |_| true);
            let mut history = History::new();
            let _ = computed_project(&baseline(parameters), &rounds, None, Some(&mut history));
            history
        })
    }
}
