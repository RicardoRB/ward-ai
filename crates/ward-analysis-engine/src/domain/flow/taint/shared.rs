//! What the taint rules of one file compute from its graphs and the graphs around it, so the first
//! rule that needs it builds it and the other rules read it instead of building it again. The
//! files of one dependency component (the files whose closure with themselves is the same set)
//! share the parts that read every graph of that set, built once by the first file that needs them.

use super::catalog::{GraphCatalog, Quick};
use super::dispatched::{self, Known};
use super::file::{by_key, call_keys, reach_through};
use super::local::LocalMethod;
use super::member_lookups;
use super::summary::ProjectSummaries;
use super::unfollowed::Declared;
use super::bound_getters;
use super::postings::{ClosureDeclarations, ClosureExternals, ClosureSites, DeclarationPostings, FileSet};
use crate::domain::flow::RelatedGraphs;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSiteKind};

/// The parts that read every graph of a dependency component: its files and the files they depend
/// on. Each is a set over the graphs, so it is the same for every file of the component, or, for
/// the methods of other files, an index that each file reads without its own graphs.
#[derive(Debug)]
pub struct ComponentShared {
    graphs: Arc<[ControlFlowGraph]>,
    parts: Parts,
    external: OnceLock<ExternalIndex>,
}

impl ComponentShared {
    /// The shared parts of the component whose graphs, in path order, are `graphs`.
    #[must_use]
    pub fn new(graphs: Arc<[ControlFlowGraph]>) -> Self {
        Self { graphs, parts: Parts::default(), external: OnceLock::new() }
    }

    /// The graphs of the component, in path order.
    #[must_use]
    pub fn graphs(&self) -> &Arc<[ControlFlowGraph]> {
        &self.graphs
    }
}

/// What the analysis reads about each reached method of a file that no specification changes,
/// in the key order of the reached methods: the reached graphs are never renamed for a rule, so
/// every rule reads the same graphs. The facts of a method are those of its graph before a rule
/// marks it.
#[derive(Debug, Default, PartialEq)]
pub(super) struct ReachFacts {
    /// The content types each parameter is checked against.
    pub(super) typed: Vec<Arc<BTreeMap<usize, BTreeSet<String>>>>,
    /// The parameters each method checks against an allow-list.
    pub(super) checked: Vec<Arc<BTreeSet<usize>>>,
    /// The names each graph names in a site.
    pub(super) named: Vec<Arc<BTreeSet<String>>>,
    /// How many sites each graph has; a marked graph with as many names the same names.
    pub(super) sites: Vec<usize>,
    /// The qualifiers of the reached methods, by `name/arity`.
    pub(super) followed: BTreeMap<String, BTreeSet<String>>,
}

impl ReachFacts {
    pub(super) fn of(reach: &BTreeMap<String, LocalMethod>, catalog: Option<&GraphCatalog>) -> Self {
        let mut facts = Self::default();
        for method in reach.values() {
            let name_key = LocalMethod::key_of(&method.name, method.arity);
            match catalog.and_then(|catalog| catalog.get(&method.graph)) {
                Some(known) => {
                    facts.typed.push(Arc::clone(&known.typed));
                    facts.checked.push(Arc::clone(&known.checked));
                    facts.named.push(Arc::clone(&known.named));
                    facts.sites.push(known.sites);
                    facts.followed.entry(name_key).or_default().extend(known.qualifiers.iter().cloned());
                }
                None => {
                    facts.typed.push(Arc::new(super::typed_calls::typed_parameters(method)));
                    facts.checked.push(Arc::new(super::guarded_calls::checked_parameters(method)));
                    facts.named.push(Arc::new(super::summary::named(&method.graph).into_iter().map(str::to_owned).collect()));
                    facts.sites.push(site_count(&method.graph));
                    facts.followed.entry(name_key).or_default().extend(method.qualifiers());
                }
            }
        }
        facts
    }
}

/// Methods of other files that a file reads, with their facts.
#[derive(Debug, Clone, Copy)]
pub(super) struct Reached<'s> {
    pub(super) methods: &'s BTreeMap<String, LocalMethod>,
    pub(super) facts: &'s ReachFacts,
    /// Whether a rule works out which of the methods return a clean value whatever they are passed.
    /// That only takes taint away, so a file with no finding without it has none with it.
    pub(super) cleaning: bool,
}

/// The reached methods whose summary or marks a body that the file analyses can read: those that a
/// site of the file names and, through each method whose summary the project does not give, those
/// that its sites name. The summary of a method that the project knows depends on no file, so what
/// it calls changes nothing for this one.
#[derive(Debug)]
struct Near {
    methods: BTreeMap<String, LocalMethod>,
    facts: ReachFacts,
    /// The methods whose sites were read too.
    followed: HashSet<String, Quick>,
}

impl Near {
    /// None when a body the file analyses has a check that a membership may vouch for: its proof
    /// reads the methods behind the ones it names.
    fn of(graphs: &[ControlFlowGraph], reach: Vec<(&str, Cow<'_, LocalMethod>)>, project: &ProjectSummaries, catalog: Option<&GraphCatalog>) -> Option<Self> {
        if member_lookups::reads_whole_bodies(graphs) {
            return None;
        }
        let reached = reach.len();
        let mut by_name: HashMap<&str, Vec<(&str, &LocalMethod)>, Quick> = HashMap::default();
        for (key, method) in &reach {
            by_name.entry(method.name.as_str()).or_default().push((key, method));
        }
        let mut pending: Vec<&str> = graphs.iter().flat_map(super::summary::named).collect();
        let mut methods = BTreeMap::new();
        let mut followed = HashSet::default();
        while let Some(name) = pending.pop() {
            // each name is read once: its methods are taken out
            for (key, method) in by_name.remove(name).unwrap_or_default() {
                if !project.knows(key, method) {
                    if member_lookups::reads_whole_bodies(std::slice::from_ref(&method.graph)) {
                        return None;
                    }
                    pending.extend(super::summary::named(&method.graph));
                    followed.insert(key.to_owned());
                }
                methods.insert(key.to_owned(), method.clone());
            }
        }
        let facts = ReachFacts::of(&methods, catalog);
        log::debug!("event=taint-near-methods reached={} near={} followed={}", reached, methods.len(), followed.len());
        Some(Self { methods, facts, followed })
    }
}

/// The number of sites of a graph.
pub(super) fn site_count(graph: &ControlFlowGraph) -> usize {
    graph.blocks().iter().map(|block| block.sites.len()).sum()
}

/// The reached methods of a file with their facts, and, for each method that one rule reads in key
/// order, its place among the reached methods: a key of a reached method always holds that method,
/// since the reached methods replace the file's own methods of the same key.
pub(super) struct Reused<'s> {
    pub(super) facts: &'s ReachFacts,
    pub(super) at: Vec<Option<usize>>,
    /// See [`Reached::cleaning`].
    pub(super) cleaning: bool,
}

impl<'s> Reused<'s> {
    pub(super) fn new(reach: Reached<'s>, methods: &BTreeMap<String, LocalMethod>) -> Self {
        let mut reached = reach.methods.keys().enumerate().peekable();
        let at = methods
            .keys()
            .map(|key| {
                while reached.next_if(|(_, next)| next.as_str() < key.as_str()).is_some() {}
                reached.next_if(|(_, next)| *next == key).map(|(index, _)| index)
            })
            .collect();
        Self { facts: reach.facts, at, cleaning: reach.cleaning }
    }
}

/// The parts that are sets over the graphs of a file and the graphs around it.
#[derive(Debug, Default)]
struct Parts {
    known: OnceLock<Known>,
    sites: OnceLock<SiteIndex>,
    bound: OnceLock<BTreeMap<String, BTreeSet<String>>>,
    declared: OnceLock<Declared>,
}

/// The parts of the preparation of a file that no specification changes. A value belongs to one
/// file: it is filled from the graphs and the related graphs of the first call and is read, for
/// the same file, by every later call. Within a component, the parts that read every graph come
/// from the component.
#[derive(Debug, Default)]
pub struct FileShared {
    component: Option<Arc<ComponentShared>>,
    parts: Parts,
    reach: OnceLock<BTreeMap<String, LocalMethod>>,
    facts: OnceLock<ReachFacts>,
    near: OnceLock<Option<Near>>,
    /// The methods around a file that is in no component.
    external: OnceLock<ExternalIndex>,
    /// The sites of the file's own graphs.
    own_sites: OnceLock<SiteIndex>,
    builds: AtomicUsize,
    /// What the project's graphs hold that no file changes, when the project built it.
    catalog: Option<Arc<GraphCatalog>>,
    /// The sites of the file and the files around it, read from the project's postings.
    closure_sites: Option<ClosureSites>,
    /// What the file and the files around it declare, read from the project's postings.
    closure_declared: Option<(Known, Declared, ClosureExternals)>,
    /// Verify mode (#1395): the path of the file and what is read alone of the graphs around it with
    /// their syntax nodes, when those the rules read are slim.
    #[cfg(any(test, feature = "verify-shared"))]
    full: Option<(String, Box<Alone>)>,
    /// Verify mode: what is read alone of the graphs around the file that the rules read.
    #[cfg(any(test, feature = "verify-shared"))]
    alone: Kept,
    /// How many times a rule found nothing kept and read the file alone again.
    #[cfg(test)]
    rebuilt: AtomicUsize,
}

/// Verify mode: the graphs around a file read for it alone, and the parts built from them alone,
/// with no component, catalog or postings. Every part is built here, before any rule is in sight,
/// so no rule can influence one: a shared part that depended on the first rule that read it would
/// still differ from the part here. Only the near methods, which depend on the project of a rule,
/// wait for it. The rules of the file read these parts instead of building them again each time.
#[cfg(any(test, feature = "verify-shared"))]
#[derive(Debug)]
pub struct Alone {
    related: RelatedGraphs,
    shared: FileShared,
}

/// Verify mode: where the parts read alone of a file come from.
#[cfg(any(test, feature = "verify-shared"))]
#[derive(Debug, Default)]
enum Kept {
    /// None are kept: a rule builds them.
    #[default]
    Nothing,
    /// These parts are those of an [`Alone`]: they were built from the graphs alone already, and
    /// building them again would only compare the same function with itself.
    Itself,
    Held(Box<Alone>),
}

/// Verify mode: the parts read alone that one rule reads.
#[cfg(any(test, feature = "verify-shared"))]
pub(super) enum AloneParts<'a> {
    Kept(&'a RelatedGraphs, &'a FileShared),
    Built(Box<Alone>),
}

#[cfg(any(test, feature = "verify-shared"))]
impl AloneParts<'_> {
    pub(super) fn parts(&self) -> (&RelatedGraphs, &FileShared) {
        match self {
            Self::Kept(related, shared) => (related, shared),
            Self::Built(alone) => alone.parts(),
        }
    }
}

#[cfg(any(test, feature = "verify-shared"))]
impl Alone {
    /// Every part of the file whose own graphs are `graphs`, with `related` around it.
    #[must_use]
    pub fn of(graphs: &[ControlFlowGraph], related: RelatedGraphs) -> Self {
        let shared = FileShared { alone: Kept::Itself, ..FileShared::default() };
        shared.known(graphs, &related);
        shared.site_index(graphs, &related);
        shared.own_sites(graphs);
        shared.bound(graphs, &related);
        shared.declared(graphs, &related);
        shared.facts(graphs, &related);
        Self { related, shared }
    }

    pub(super) fn parts(&self) -> (&RelatedGraphs, &FileShared) {
        (&self.related, &self.shared)
    }
}

// Building the shared part of a file.
impl FileShared {
    /// The parts of a file of `component`, whose related graphs are the component's graphs
    /// without the file's own, and whose own graphs are the ones the component holds for it.
    #[must_use]
    pub fn within(component: Arc<ComponentShared>) -> Self {
        Self { component: Some(component), ..Self::default() }
    }

    /// These parts reading the facts of the project's graphs from `catalog`.
    #[must_use]
    pub fn with_catalog(mut self, catalog: Arc<GraphCatalog>) -> Self {
        self.catalog = Some(catalog);
        self
    }

    /// The component's parts when the file has one, else its own, with the graphs to build them from.
    fn parts<'a>(&'a self, graphs: &'a [ControlFlowGraph], related: &'a RelatedGraphs) -> (&'a Parts, Every<'a>) {
        match &self.component {
            Some(component) => (&component.parts, Every::Component(&component.graphs)),
            None => (&self.parts, Every::File(graphs, related)),
        }
    }

    fn built<'c, T>(&self, cell: &'c OnceLock<T>, build: impl FnOnce() -> T) -> &'c T {
        cell.get_or_init(|| {
            self.builds.fetch_add(1, Ordering::Relaxed);
            build()
        })
    }

    /// The methods and subtypes that the graphs and the related graphs declare.
    pub(super) fn known<'a>(&'a self, graphs: &'a [ControlFlowGraph], related: &'a RelatedGraphs) -> &'a Known {
        if let Some((known, ..)) = &self.closure_declared {
            return known;
        }
        let (parts, every) = self.parts(graphs, related);
        self.built(&parts.known, || dispatched::known(every.iter(), self.catalog.as_deref()))
    }

    /// These parts reading the names of the sites of the graphs and the related graphs from
    /// `sites`, which holds the sites of the file's graphs and of the graphs around it.
    #[must_use]
    pub fn with_sites(mut self, sites: ClosureSites) -> Self {
        self.closure_sites = Some(sites);
        self
    }

    /// These parts reading what the graphs and the related graphs declare from `postings`; `with_own`
    /// holds the file and the files around it, `related` the files around it alone.
    #[must_use]
    pub fn with_declarations(mut self, postings: &Arc<DeclarationPostings>, with_own: FileSet, related: FileSet) -> Self {
        self.closure_declared = Some((
            Known::Closure(ClosureDeclarations::new(Arc::clone(postings), with_own.clone())),
            Declared::Closure(ClosureDeclarations::new(Arc::clone(postings), with_own)),
            ClosureExternals::new(Arc::clone(postings), related),
        ));
        self
    }
}

// What verify mode reads alone, to compare with what is shared and with the slim graphs.
#[cfg(any(test, feature = "verify-shared"))]
impl FileShared {
    /// These parts of the file at `path`, whose related graphs with all their nodes `full` reads.
    #[must_use]
    pub fn with_full_related(mut self, path: &str, full: Alone) -> Self {
        self.full = Some((path.to_owned(), Box::new(full)));
        self
    }

    /// The path and what was given to `with_full_related`.
    pub(super) fn full_related(&self) -> Option<(&str, &Alone)> {
        self.full.as_ref().map(|(path, full)| (path.as_str(), full.as_ref()))
    }

    /// What a rule reads alone of the file whose own graphs are `graphs`, with `related` around it:
    /// the parts kept by `verified`, these parts when they were built alone, else parts built now.
    pub(super) fn alone<'a>(&'a self, graphs: &[ControlFlowGraph], related: &'a RelatedGraphs) -> AloneParts<'a> {
        match &self.alone {
            Kept::Itself => AloneParts::Kept(related, self),
            Kept::Held(alone) => AloneParts::Kept(&alone.related, &alone.shared),
            Kept::Nothing => {
                #[cfg(test)]
                self.rebuilt.fetch_add(1, Ordering::Relaxed);
                AloneParts::Built(Box::new(Alone::of(graphs, RelatedGraphs::new(related.iter().cloned().collect()))))
            }
        }
    }

    /// How many parts were built for the kept graphs and for the full ones, and how many times a
    /// rule read the file alone again.
    #[cfg(test)]
    pub(crate) fn alone_work(&self) -> (usize, usize, usize) {
        let kept = match &self.alone {
            Kept::Held(alone) => Some(alone.as_ref()),
            _ => None,
        };
        let full = self.full.as_ref().map(|(_, full)| full.as_ref());
        let held = [kept, full].map(|alone| alone.map_or(0, |alone| alone.shared.builds()));
        let again = [Some(self), kept.map(|alone| &alone.shared), full.map(|alone| &alone.shared)];
        (held[0], held[1], again.into_iter().flatten().map(|shared| shared.rebuilt.load(Ordering::Relaxed)).sum())
    }
}

// Call sites and declared names of the file.
impl FileShared {
    /// The names of the sites of the graphs and the related graphs.
    pub(super) fn sites<'a>(&'a self, graphs: &'a [ControlFlowGraph], related: &'a RelatedGraphs) -> &'a dyn SiteNames {
        match &self.closure_sites {
            Some(sites) => sites,
            None => self.site_index(graphs, related),
        }
    }

    /// The names of the sites of the graphs alone.
    pub(super) fn own_sites(&self, graphs: &[ControlFlowGraph]) -> &SiteIndex {
        self.own_sites.get_or_init(|| SiteIndex::of(graphs.iter()))
    }

    fn site_index<'a>(&'a self, graphs: &'a [ControlFlowGraph], related: &'a RelatedGraphs) -> &'a SiteIndex {
        let (parts, every) = self.parts(graphs, related);
        self.built(&parts.sites, || SiteIndex::of(every.iter()))
    }

    /// The names of the sites, as an index, whichever way they are read.
    #[cfg(any(test, feature = "verify-shared"))]
    fn site_names(&self, graphs: &[ControlFlowGraph], related: &RelatedGraphs) -> SiteIndex {
        match &self.closure_sites {
            Some(sites) => sites.materialize(),
            None => self.site_index(graphs, related).clone(),
        }
    }

    /// The annotated parameter types of the graphs and the related graphs, by annotation.
    pub(super) fn bound<'a>(&'a self, graphs: &'a [ControlFlowGraph], related: &'a RelatedGraphs) -> &'a BTreeMap<String, BTreeSet<String>> {
        let (parts, every) = self.parts(graphs, related);
        self.built(&parts.bound, || bound_getters::types_of(every.iter()))
    }

    /// The methods and owners that the graphs and the related graphs declare.
    pub(super) fn declared<'a>(&'a self, graphs: &'a [ControlFlowGraph], related: &'a RelatedGraphs) -> &'a Declared {
        if let Some((_, declared, _)) = &self.closure_declared {
            return declared;
        }
        let (parts, every) = self.parts(graphs, related);
        self.built(&parts.declared, || Declared::of(every.iter(), self.catalog.as_deref()))
    }
}

// Reach, facts and verification.
impl FileShared {
    /// The methods of the related files that the graphs call, directly or through each other. The
    /// calls are read before a receiver is renamed, which changes no name or arity.
    pub(super) fn reach(&self, graphs: &[ControlFlowGraph], related: &RelatedGraphs) -> &BTreeMap<String, LocalMethod> {
        self.built(&self.reach, || by_key(self.reachable(graphs, related)))
    }

    /// The methods of `reach`, borrowed where they can be.
    fn reachable<'a>(&'a self, graphs: &[ControlFlowGraph], related: &'a RelatedGraphs) -> Vec<(&'a str, Cow<'a, LocalMethod>)> {
        let (called, catalog) = (call_keys(graphs), self.catalog.as_deref());
        if let Some((_, _, externals)) = &self.closure_declared {
            return reach_through(externals, |at| externals.graph_at(at), &(0..0), called, graphs, catalog);
        }
        if let Some(component) = &self.component {
            let index = self.built(&component.external, || ExternalIndex::of(component.graphs.iter(), catalog));
            let (_, skipped) = related.parts();
            return reach_through(index, |at| &component.graphs[at], &skipped, called, graphs, catalog);
        }
        let around: Vec<&ControlFlowGraph> = related.iter().collect();
        let index = self.external.get_or_init(|| ExternalIndex::of(around.iter().copied(), catalog));
        reach_through(index, |at| around[at], &(0..0), called, graphs, catalog)
    }

    /// What every rule reads about the reached methods that no specification changes.
    pub(super) fn facts(&self, graphs: &[ControlFlowGraph], related: &RelatedGraphs) -> &ReachFacts {
        let reach = self.reach(graphs, related);
        self.built(&self.facts, || {
            let facts = ReachFacts::of(reach, self.catalog.as_deref());
            log::debug!(
                "event=taint-reach-facts methods={} names={}",
                facts.named.len(),
                facts.named.iter().map(|named| named.len()).sum::<usize>()
            );
            facts
        })
    }

    /// Every reached method with its facts.
    pub(super) fn reached(&self, graphs: &[ControlFlowGraph], related: &RelatedGraphs) -> Reached<'_> {
        Reached { methods: self.reach(graphs, related), facts: self.facts(graphs, related), cleaning: true }
    }

    /// The near methods of the file for a rule whose summaries are `project`, or none when the rule
    /// must read every reached method. The projects of the rules know the same methods, since they
    /// read the same graphs; one that does not know a method the near ones stop at reads them all.
    pub(super) fn near(&self, graphs: &[ControlFlowGraph], related: &RelatedGraphs, project: &ProjectSummaries) -> Option<Reached<'_>> {
        let near = self.near.get_or_init(|| Near::of(graphs, self.reachable(graphs, related), project, self.catalog.as_deref())).as_ref()?;
        let known = near.methods.iter().all(|(key, method)| near.followed.contains(key) || project.knows(key, method));
        known.then_some(Reached { methods: &near.methods, facts: &near.facts, cleaning: true })
    }

    /// Whether the file reads the parts of a dependency component.
    #[must_use]
    pub fn in_component(&self) -> bool {
        self.component.is_some()
    }

    /// Verify mode: panics, naming the part, when a part that these parts share differs from the
    /// part that `alone` built for the same file from the graphs read for it alone; else gives these
    /// parts keeping `alone`, for the rules of the file to read.
    #[cfg(any(test, feature = "verify-shared"))]
    #[must_use]
    pub fn verified(mut self, path: &str, graphs: &[ControlFlowGraph], related: &RelatedGraphs, alone: Alone) -> Self {
        self.verify(path, graphs, related, &alone);
        self.alone = Kept::Held(Box::new(alone));
        self
    }

    #[cfg(any(test, feature = "verify-shared"))]
    fn verify(&self, path: &str, graphs: &[ControlFlowGraph], related: &RelatedGraphs, alone: &Alone) {
        let same = |part: &str, equal: bool| assert!(equal, "shared taint part `{part}` of {path} differs from the part built for the file alone");
        let (alone_related, alone) = alone.parts();
        same("related graphs", related.iter().eq(alone_related.iter()));
        same("known methods", self.known(graphs, related) == alone.known(graphs, alone_related));
        same("site names", self.site_names(graphs, related) == alone.site_names(graphs, alone_related));
        same("bound types", self.bound(graphs, related) == alone.bound(graphs, alone_related));
        same("declared methods", self.declared(graphs, related) == alone.declared(graphs, alone_related));
        let reached = |reach: &BTreeMap<String, LocalMethod>| reach.iter().map(|(key, method)| (key.clone(), method.graph.clone())).collect::<Vec<_>>();
        same("reached methods", reached(self.reach(graphs, related)) == reached(alone.reach(graphs, alone_related)));
        same("reached method facts", self.facts(graphs, related) == alone.facts(graphs, alone_related));
    }

    /// How many times a shared part was built for this file, or for its component by this file.
    #[must_use]
    pub fn builds(&self) -> usize {
        self.builds.load(Ordering::Relaxed)
    }
}

/// Every graph a set part reads: the component's, which hold the file's own, or the file's own
/// and the related ones.
#[derive(Clone, Copy)]
enum Every<'a> {
    Component(&'a [ControlFlowGraph]),
    File(&'a [ControlFlowGraph], &'a RelatedGraphs),
}

impl<'a> Every<'a> {
    fn iter(self) -> Box<dyn Iterator<Item = &'a ControlFlowGraph> + 'a> {
        match self {
            Self::Component(graphs) => Box::new(graphs.iter()),
            Self::File(graphs, related) => Box::new(graphs.iter().chain(related.iter())),
        }
    }
}

/// The methods of other files by their external key `owner#name/arity`, each with the place of
/// every graph that declares it, so a file that skips its own graphs keeps a key that exactly one
/// other graph declares, as an index of the related graphs alone would.
#[derive(Debug, Default)]
pub(super) struct ExternalIndex {
    keys: HashMap<Arc<str>, Vec<usize>, Quick>,
    /// The keys of each `name/arity`, in key order.
    by_name: HashMap<Arc<str>, Vec<Arc<str>>, Quick>,
}

/// What `reach_through` reads of the methods of other files.
pub(super) trait Externals {
    /// The keys of `name_key`, in key order.
    fn named(&self, name_key: &str) -> &[Arc<str>];

    /// The place of the one graph outside `skipped` that declares `key`; none when no graph or
    /// two graphs there declare it.
    fn unique(&self, key: &str, skipped: &Range<usize>) -> Option<usize>;
}

impl Externals for ExternalIndex {
    fn named(&self, name_key: &str) -> &[Arc<str>] {
        self.by_name.get(name_key).map_or(&[], Vec::as_slice)
    }

    fn unique(&self, key: &str, skipped: &Range<usize>) -> Option<usize> {
        let mut outside = self.keys.get(key)?.iter().filter(|at| !skipped.contains(at));
        let first = *outside.next()?;
        outside.next().is_none().then_some(first)
    }
}

impl ExternalIndex {
    pub(super) fn of<'g>(graphs: impl Iterator<Item = &'g ControlFlowGraph>, catalog: Option<&GraphCatalog>) -> Self {
        let mut keys: HashMap<Arc<str>, Vec<usize>, Quick> = HashMap::default();
        let mut by_name: HashMap<Arc<str>, Vec<Arc<str>>, Quick> = HashMap::default();
        for (at, graph) in graphs.enumerate() {
            let (key, name_key) = match catalog.and_then(|catalog| catalog.get(graph)) {
                Some(known) => match &known.external {
                    Some(external) => external.clone(),
                    None => continue,
                },
                None => {
                    let Some(signature) = LocalMethod::signature(graph).filter(|signature| !signature.owner.is_empty()) else {
                        continue;
                    };
                    let name_key = signature.name_key();
                    (Arc::from(format!("{}#{name_key}", signature.owner)), Arc::from(name_key))
                }
            };
            match keys.get_mut(&key) {
                Some(places) => places.push(at),
                None => {
                    by_name.entry(name_key).or_default().push(key.clone());
                    keys.insert(key, vec![at]);
                }
            }
        }
        by_name.values_mut().for_each(|named| named.sort_unstable());
        Self { keys, by_name }
    }

    /// The names of the methods whose key two or more graphs declare.
    pub(super) fn ambiguous(&self) -> impl Iterator<Item = &str> {
        self.keys.iter().filter(|(_, places)| places.len() > 1).filter_map(|(key, _)| {
            let name_key = key.rsplit_once('#')?.1;
            Some(name_key.rsplit_once('/')?.0)
        })
    }
}

/// What the entries of a specification ask about the sites of a file and the files around it.
pub(super) trait SiteNames {
    /// Whether a parameter carries the annotation.
    fn has_annotation(&self, annotation: &str) -> bool;

    /// Whether a site of `kind` is named `name`, or, for a name that ends in `*`, starts with
    /// `prefix` and goes on.
    fn has_name(&self, kind: FlowSiteKind, name: &str, prefix: Option<&str>) -> bool;
}

/// The names of the sites of a file and of the files around it, by kind, and the annotations of
/// its parameters.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct SiteIndex {
    names: BTreeMap<FlowSiteKind, BTreeSet<String>>,
    annotations: BTreeSet<String>,
}

impl SiteIndex {
    /// The names of the calls.
    pub(super) fn calls(&self) -> impl Iterator<Item = &String> {
        self.names.get(&FlowSiteKind::Call).into_iter().flatten()
    }

    pub(super) fn of<'g>(graphs: impl Iterator<Item = &'g ControlFlowGraph>) -> Self {
        let mut index = Self::default();
        let sites = graphs
            .flat_map(|graph| graph.blocks().iter())
            .flat_map(|block| block.sites.iter());
        for site in sites {
            let names = index.names.entry(site.kind).or_default();
            if !names.contains(site.name.as_str()) {
                names.insert(site.name.to_string());
            }
            if site.kind == FlowSiteKind::Parameter {
                index.annotations.extend(site.annotations.iter().map(ToString::to_string));
            }
        }
        index
    }

    #[cfg(any(test, feature = "verify-shared"))]
    pub(super) const fn from_parts(names: BTreeMap<FlowSiteKind, BTreeSet<String>>, annotations: BTreeSet<String>) -> Self {
        Self { names, annotations }
    }

    pub(super) const fn names(&self) -> &BTreeMap<FlowSiteKind, BTreeSet<String>> {
        &self.names
    }

    pub(super) const fn annotations(&self) -> &BTreeSet<String> {
        &self.annotations
    }
}

impl SiteNames for SiteIndex {
    fn has_annotation(&self, annotation: &str) -> bool {
        self.annotations.contains(annotation)
    }

    fn has_name(&self, kind: FlowSiteKind, name: &str, prefix: Option<&str>) -> bool {
        let Some(names) = self.names.get(&kind) else {
            return false;
        };
        match prefix {
            None => names.contains(name),
            Some(prefix) => names
                .range(prefix.to_owned()..)
                .take_while(|found| found.starts_with(prefix))
                .any(|found| found.len() > prefix.len()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::entry::TaintEntry;
    use super::super::file::run_shared;
    use super::super::spec::TaintSpec;
    use super::*;
    use crate::domain::flow::RelatedGraphs;
    use ward_analysis_api::domain::ir::{BasicBlock, FlowSite, Span};

    fn call(name: &str) -> FlowSite {
        FlowSite {
            kind: FlowSiteKind::Call,
            name: name.into(),
            qualifier: Default::default(),
            receiver_type: None,
            annotations: Default::default(),
            arguments: vec![Span::NOWHERE].into(),
            span: Span::NOWHERE,
        }
    }

    fn graph(body: &str, sites: Vec<FlowSite>) -> ControlFlowGraph {
        let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        blocks[0].sites = sites;
        ControlFlowGraph::new(body, Span::NOWHERE, blocks, 0, 1).unwrap()
    }

    fn spec(source: &str, sink: &str) -> TaintSpec {
        TaintSpec::new(
            vec![TaintEntry::new(FlowSiteKind::Call, source, None, None, Vec::new())],
            vec![TaintEntry::new(FlowSiteKind::Call, sink, None, None, vec![0])],
            Vec::new(),
            Vec::new(),
        )
    }

    #[test]
    fn the_rules_of_one_file_build_what_they_share_once() {
        let own = [graph("Caller#run(0)", vec![call("read"), call("exec"), call("query")])];
        let related = [graph("Helper#clean(1)", vec![call("trim")])];
        let shared = FileShared::default();
        for rule in 0..40 {
            let sink = if rule % 2 == 0 { "exec" } else { "query" };
            assert_eq!(run_shared(&own, &related, &shared, None, &spec("read", sink)).len(), 1, "{rule}");
        }
        assert_eq!(shared.builds(), 5, "the sites, the known methods, the declared methods, the reached methods and their facts");
    }

    #[test]
    fn a_rule_whose_sink_is_named_nowhere_prepares_nothing() {
        let own = [graph("Caller#run(0)", vec![call("read"), call("exec")])];
        let shared = FileShared::default();
        assert!(run_shared(&own, &[], &shared, None, &spec("read", "launch")).is_empty());
        assert_eq!(shared.builds(), 1, "only the index of names");
    }

    #[test]
    fn a_rule_whose_source_is_named_nowhere_prepares_nothing() {
        let own = [graph("Caller#run(0)", vec![call("read"), call("exec")])];
        let related = [graph("Helper#fetch(0)", vec![call("load")])];
        let shared = FileShared::default();
        assert!(run_shared(&own, &related, &shared, None, &spec("receive", "exec")).is_empty());
        assert_eq!(shared.builds(), 1, "only the index of names");
        assert_eq!(run_shared(&own, &related, &shared, None, &spec("load", "exec")).len(), 0, "a source in a related file passes the gate");
        assert_eq!(shared.builds(), 5);
    }

    fn parameter(annotation: &str, type_name: &str) -> FlowSite {
        FlowSite {
            kind: FlowSiteKind::Parameter,
            name: "p".into(),
            receiver_type: Some(type_name.into()),
            annotations: vec![annotation.to_owned()].into(),
            ..call("p")
        }
    }

    /// Three files that depend on each other, one dependency component. `Shop#price(1)` is
    /// declared by the first two files, so only the third file sees two declarations of it and
    /// leaves it out; each of the first two reads the other's.
    fn component() -> Vec<Vec<ControlFlowGraph>> {
        vec![
            vec![graph("Cart#total(0)", vec![call("price"), call("tax")]), graph("Shop#price(1)", vec![call("rate")])],
            vec![graph("Shop#price(1)", vec![call("discount")]), graph("Shop#rate(1)", vec![parameter("@Body", "Order")])],
            vec![graph("Tax#tax(1)", vec![call("rate"), call("price")]), graph("Tax#unknown(1)", vec![call("other")])],
        ]
    }

    #[test]
    fn every_file_of_a_component_reads_the_parts_it_would_build_alone() {
        let files = component();
        let all: Arc<[ControlFlowGraph]> = files.iter().flatten().cloned().collect::<Vec<_>>().into();
        let component = Arc::new(ComponentShared::new(all.clone()));
        let mut start = 0;
        for (index, own) in files.iter().enumerate() {
            let others: Vec<ControlFlowGraph> = files.iter().enumerate().filter(|(other, _)| *other != index).flat_map(|(_, graphs)| graphs.clone()).collect();
            let alone_related = RelatedGraphs::new(others);
            let alone = FileShared::default();
            let shared_related = RelatedGraphs::around(all.clone(), start..start + own.len());
            let shared = FileShared::within(component.clone());
            assert_eq!(shared_related.iter().collect::<Vec<_>>(), alone_related.iter().collect::<Vec<_>>(), "file {index}: related graphs");
            assert_eq!(shared.known(own, &shared_related), alone.known(own, &alone_related), "file {index}: known methods");
            assert_eq!(shared.site_names(own, &shared_related), alone.site_names(own, &alone_related), "file {index}: site names");
            assert_eq!(shared.bound(own, &shared_related), alone.bound(own, &alone_related), "file {index}: bound types");
            assert_eq!(shared.declared(own, &shared_related), alone.declared(own, &alone_related), "file {index}: declared methods");
            let reached = |found: &BTreeMap<String, LocalMethod>| found.iter().map(|(key, method)| (key.clone(), method.graph.clone())).collect::<Vec<_>>();
            assert_eq!(reached(shared.reach(own, &shared_related)), reached(alone.reach(own, &alone_related)), "file {index}: reached methods");
            start += own.len();
        }
        let third = FileShared::within(component.clone());
        let third_related = RelatedGraphs::around(all.clone(), 4..6);
        assert!(!third.reach(&files[2], &third_related).contains_key("Shop#price/1"), "two files declare it");
        assert!(third.reach(&files[2], &third_related).contains_key("Shop#rate/1"), "one file declares it");
        let first = FileShared::within(component);
        assert!(first.reach(&files[0], &RelatedGraphs::around(all, 0..2)).contains_key("Shop#price/1"), "only the second file declares it");
    }

    /// The own and related graphs of a file, and what verify mode reads alone of them.
    fn verified_against_alone(shared: FileShared) {
        let (own, related) = verified_file();
        let alone = Alone::of(&own, RelatedGraphs::new(related.iter().cloned().collect()));
        let _ = shared.verified("Caller.java", &own, &related, alone);
    }

    fn verified_file() -> (Vec<ControlFlowGraph>, RelatedGraphs) {
        let own = vec![graph("Caller#run(0)", vec![call("clean")])];
        let related = vec![graph("Helper#clean(1)", vec![call("trim"), parameter("@Body", "Order")])];
        (own, RelatedGraphs::new(related))
    }

    /// Own and related graphs that no part of `verified_file` matches.
    fn other_file() -> (Vec<ControlFlowGraph>, RelatedGraphs) {
        let own = vec![graph("Other#go(0)", vec![call("wash")])];
        let related = vec![graph("Tool#wash(1)", vec![call("scrub"), parameter("@Path", "Item")])];
        (own, RelatedGraphs::new(related))
    }

    #[test]
    fn parts_built_from_the_graphs_of_the_file_pass_the_check() {
        let (own, related) = verified_file();
        let shared = FileShared::default();
        shared.facts(&own, &related);
        verified_against_alone(shared);
    }

    #[test]
    #[should_panic(expected = "shared taint part `known methods` of Caller.java differs")]
    fn known_methods_built_from_other_graphs_fail_the_check() {
        let (own, related) = other_file();
        let shared = FileShared::default();
        shared.known(&own, &related);
        verified_against_alone(shared);
    }

    #[test]
    #[should_panic(expected = "shared taint part `site names` of Caller.java differs")]
    fn site_names_built_from_other_graphs_fail_the_check() {
        let (own, related) = other_file();
        let shared = FileShared::default();
        shared.site_index(&own, &related);
        verified_against_alone(shared);
    }

    #[test]
    #[should_panic(expected = "shared taint part `bound types` of Caller.java differs")]
    fn bound_types_built_from_other_graphs_fail_the_check() {
        let (own, related) = other_file();
        let shared = FileShared::default();
        shared.bound(&own, &related);
        verified_against_alone(shared);
    }

    #[test]
    #[should_panic(expected = "shared taint part `declared methods` of Caller.java differs")]
    fn declared_methods_built_from_other_graphs_fail_the_check() {
        let (own, related) = other_file();
        let shared = FileShared::default();
        shared.declared(&own, &related);
        verified_against_alone(shared);
    }

    #[test]
    #[should_panic(expected = "shared taint part `reached methods` of Caller.java differs")]
    fn reached_methods_built_from_other_graphs_fail_the_check() {
        let (own, related) = other_file();
        let shared = FileShared::default();
        shared.reach(&own, &related);
        verified_against_alone(shared);
    }

    #[test]
    #[should_panic(expected = "shared taint part `reached method facts` of Caller.java differs")]
    fn facts_that_differ_from_those_of_the_reached_methods_fail_the_check() {
        let shared = FileShared::default();
        shared.facts.set(ReachFacts::default()).expect("no facts yet");
        verified_against_alone(shared);
    }

    #[test]
    fn the_site_names_of_a_file_hold_the_names_of_its_own_and_related_graphs() {
        let own = [graph("Caller#run(0)", vec![call("read")])];
        let related = [graph("Helper#clean(1)", vec![call("trim"), parameter("@Body", "Order")])];
        let related = RelatedGraphs::new(related.to_vec());
        let names = FileShared::default().site_names(&own, &related);
        let calls: Vec<&str> = names.names()[&FlowSiteKind::Call].iter().map(String::as_str).collect();
        assert_eq!(calls, ["read", "trim"]);
        assert!(names.has_annotation("@Body") && !names.has_annotation("@Path"));
    }

    #[test]
    fn the_declared_methods_of_a_file_hold_those_of_its_own_and_related_graphs() {
        let own = [graph("Caller#run(0)", Vec::new())];
        let related = [graph("Helper#clean(1)", Vec::new())];
        let related = RelatedGraphs::new(related.to_vec());
        let shared = FileShared::default();
        let declared = shared.declared(&own, &related);
        assert!(declared.has_method("clean/1") && declared.has_method("run/0") && !declared.has_method("other/0"));
        assert!(declared.has_owner("Helper") && declared.has_owner("Caller") && !declared.has_owner("Other"));
    }
}
