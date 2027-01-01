//! What the taint analysis reads about each graph of a project that depends on the graph alone, built
//! once for the project. A file reads it for every graph around it instead of reading the graph
//! again, so the files whose closures differ (a chain) do not each scan every graph of theirs.
//! A graph the catalog does not hold is read from the graph.

use super::guarded_calls::checked_parameters;
use super::local::LocalMethod;
use super::shared::site_count;
use super::typed_calls::typed_parameters;
use super::unfollowed::{member_key, owner_names};
use ward_analysis_api::domain::ir::ControlFlowGraph;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::sync::Arc;

/// What the analysis reads about one graph. A project holds one for each of its graphs, so its
/// lists are exact, its texts and equal sets are held once (#1395).
#[derive(Debug)]
pub(super) struct GraphFacts {
    /// The external key `owner#name/arity` and `name/arity` of the method the graph is the body of,
    /// when it has an owner.
    pub(super) external: Option<(Arc<str>, Arc<str>)>,
    /// The graph as a method of a related file, when its body names one. It shares the blocks of
    /// the graph.
    pub(super) method: Option<Box<LocalMethod>>,
    /// The `name/arity` of every call of the graph.
    pub(super) calls: Box<[Arc<str>]>,
    /// The content types each parameter is checked against.
    pub(super) typed: Arc<BTreeMap<usize, BTreeSet<String>>>,
    /// The parameters the graph checks against an allow-list.
    pub(super) checked: Arc<BTreeSet<usize>>,
    /// The names the graph names in a site.
    pub(super) named: Arc<BTreeSet<String>>,
    /// How many sites the graph has.
    pub(super) sites: usize,
    /// The qualifiers a call of the method as a related method can have.
    pub(super) qualifiers: Box<[String]>,
    /// The keys and values the graph declares, when it is a mark.
    pub(super) marks: Box<[(String, String)]>,
    /// The `name/arity` of the method the graph is the body of.
    pub(super) declared: Option<Arc<str>>,
    /// The owner of that method and its simple name, when it has an owner.
    pub(super) owners: Box<[Arc<str>]>,
    /// The member key `#name/arity` of that method, when nothing owns it.
    pub(super) free: Option<Arc<str>>,
}

/// The keys and sets that the facts built so far hold, so that equal ones are one allocation.
#[derive(Default)]
struct Held {
    keys: HashSet<Arc<str>, Quick>,
    typed: HashSet<Arc<BTreeMap<usize, BTreeSet<String>>>, Quick>,
    checked: HashSet<Arc<BTreeSet<usize>>, Quick>,
    named: HashSet<Arc<BTreeSet<String>>, Quick>,
}

impl Held {
    fn key(&mut self, key: &str) -> Arc<str> {
        if let Some(held) = self.keys.get(key) {
            return Arc::clone(held);
        }
        let held: Arc<str> = Arc::from(key);
        self.keys.insert(Arc::clone(&held));
        held
    }
}

/// The one of `held` that equals `value`, which joins them when there is none.
fn once<T: Eq + Hash>(held: &mut HashSet<Arc<T>, Quick>, value: T) -> Arc<T> {
    if let Some(held) = held.get(&value) {
        return Arc::clone(held);
    }
    let value = Arc::new(value);
    held.insert(Arc::clone(&value));
    value
}

impl GraphFacts {
    fn of(graph: &ControlFlowGraph, held: &mut Held) -> Self {
        let signature = LocalMethod::signature(graph);
        let declared = signature.as_ref().map(|signature| held.key(&signature.name_key()));
        let owners = signature.as_ref().map(owner_names).unwrap_or_default().iter().map(|owner| held.key(owner)).collect();
        let free = signature.as_ref().filter(|signature| signature.owner.is_empty()).map(|signature| held.key(&member_key(signature)));
        let external = signature
            .filter(|signature| !signature.owner.is_empty())
            .map(|signature| (held.key(&member_key(&signature)), held.key(&signature.name_key())));
        let method = LocalMethod::parse(graph).map(|method| Box::new(method.into_external(false)));
        let calls = super::file::call_keys(std::slice::from_ref(graph)).iter().map(|call| held.key(call)).collect();
        let (typed, checked, qualifiers) = match &method {
            Some(method) => (typed_parameters(method), checked_parameters(method), method.qualifiers()),
            None => (BTreeMap::new(), BTreeSet::new(), Vec::new()),
        };
        Self {
            external,
            method,
            calls,
            typed: once(&mut held.typed, typed),
            checked: once(&mut held.checked, checked),
            named: once(&mut held.named, super::summary::named(graph).into_iter().map(str::to_owned).collect()),
            sites: site_count(graph),
            qualifiers: qualifiers.into_boxed_slice(),
            marks: super::dispatched::declared_marks(graph).into_boxed_slice(),
            declared,
            owners,
            free,
        }
    }
}

/// The facts of the graphs of a project, found by the identity of the graph: a list of exact size in
/// the order of the identities.
#[derive(Debug, Default)]
pub struct GraphCatalog {
    facts: Box<[((usize, usize), GraphFacts)]>,
}

impl GraphCatalog {
    /// The facts of `graphs`.
    #[must_use]
    pub fn of(graphs: &[ControlFlowGraph]) -> Self {
        Self::of_all(graphs)
    }

    /// Like `of` for graphs that are not held in one list, which are read where they are.
    pub fn of_all<'g>(graphs: impl IntoIterator<Item = &'g ControlFlowGraph>) -> Self {
        let mut held = Held::default();
        let mut facts: Vec<_> = graphs.into_iter().map(|graph| (identity(graph), GraphFacts::of(graph, &mut held))).collect();
        facts.sort_unstable_by_key(|(identity, _)| *identity);
        facts.dedup_by_key(|(identity, _)| *identity);
        log::debug!("event=taint-graph-catalog graphs={}", facts.len());
        Self { facts: facts.into_boxed_slice() }
    }

    /// The facts of `graph`, when it is a graph the catalog was built from.
    pub(super) fn get(&self, graph: &ControlFlowGraph) -> Option<&GraphFacts> {
        let wanted = identity(graph);
        self.facts.binary_search_by_key(&wanted, |(identity, _)| *identity).ok().map(|at| &self.facts[at].1)
    }
}

/// The identity of a graph: the places of its shared body and blocks, which a copy of the graph
/// keeps and a rewritten graph does not.
fn identity(graph: &ControlFlowGraph) -> (usize, usize) {
    (graph.body().as_ptr() as usize, graph.blocks().as_ptr() as usize)
}

/// The hasher of the maps that every file builds over its closure. Their keys are method keys and
/// places that the project made itself, so the default hasher's protection against chosen keys
/// costs more than it protects.
pub(super) type Quick = BuildHasherDefault<Fnv>;

/// FNV-1a.
pub(super) struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}
