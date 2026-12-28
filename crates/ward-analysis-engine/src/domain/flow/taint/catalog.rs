//! What the taint analysis reads about each graph of a project that depends on the graph alone, built
//! once for the project. A file reads it for every graph around it instead of reading the graph
//! again, so the files whose closures differ (a chain) do not each scan every graph of theirs.
//! A graph the catalog does not hold is read from the graph.

use super::guarded_calls::checked_parameters;
use super::local::LocalMethod;
use super::shared::site_count;
use super::typed_calls::typed_parameters;
use ward_analysis_api::domain::ir::ControlFlowGraph;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;

/// What the analysis reads about one graph.
#[derive(Debug)]
pub(super) struct GraphFacts {
    /// The external key `owner#name/arity` and `name/arity` of the method the graph is the body of,
    /// when it has an owner.
    pub(super) external: Option<(Arc<str>, Arc<str>)>,
    /// The graph as a method of a related file, when its body names one.
    pub(super) method: Option<LocalMethod>,
    /// The `name/arity` of every call of the graph.
    pub(super) calls: Vec<String>,
    /// The content types each parameter is checked against.
    pub(super) typed: Arc<BTreeMap<usize, BTreeSet<String>>>,
    /// The parameters the graph checks against an allow-list.
    pub(super) checked: Arc<BTreeSet<usize>>,
    /// The names the graph names in a site.
    pub(super) named: Arc<BTreeSet<String>>,
    /// How many sites the graph has.
    pub(super) sites: usize,
    /// The qualifiers a call of the method as a related method can have.
    pub(super) qualifiers: Vec<String>,
    /// The keys and values the graph declares, when it is a mark.
    pub(super) marks: Vec<(String, String)>,
    /// The `name/arity` of the method the graph is the body of.
    pub(super) declared: Option<Arc<str>>,
    /// The owner of that method and its simple name, when it has an owner.
    pub(super) owners: Vec<Arc<str>>,
}

impl GraphFacts {
    fn of(graph: &ControlFlowGraph) -> Self {
        let signature = LocalMethod::signature(graph);
        let declared = signature.as_ref().map(|signature| Arc::from(signature.name_key()));
        // the `owner#name/arity` of an owned method is read from `external`
        let owners = signature
            .as_ref()
            .map(|signature| super::unfollowed::owner_keys(signature).into_iter().filter(|key| signature.owner.is_empty() || !key.contains('#')).collect())
            .unwrap_or_default();
        let external = signature
            .filter(|signature| !signature.owner.is_empty())
            .map(|signature| (Arc::from(format!("{}#{}", signature.owner, signature.name_key())), Arc::from(signature.name_key())));
        let method = LocalMethod::parse(graph).map(|method| method.into_external(false));
        let calls = super::file::call_keys(std::slice::from_ref(graph)).into_iter().collect();
        let (typed, checked, qualifiers) = match &method {
            Some(method) => (typed_parameters(method), checked_parameters(method), method.qualifiers()),
            None => (BTreeMap::new(), BTreeSet::new(), Vec::new()),
        };
        Self {
            external,
            method,
            calls,
            typed: Arc::new(typed),
            checked: Arc::new(checked),
            named: Arc::new(super::summary::named(graph).into_iter().map(str::to_owned).collect()),
            sites: site_count(graph),
            qualifiers,
            marks: super::dispatched::declared_marks(graph),
            declared,
            owners,
        }
    }
}

/// The facts of the graphs of a project, found by the identity of the graph.
#[derive(Debug, Default)]
pub struct GraphCatalog {
    facts: HashMap<(usize, usize), GraphFacts, Quick>,
}

impl GraphCatalog {
    /// The facts of `graphs`.
    #[must_use]
    pub fn of(graphs: &[ControlFlowGraph]) -> Self {
        let facts: HashMap<(usize, usize), GraphFacts, Quick> = graphs.iter().map(|graph| (identity(graph), GraphFacts::of(graph))).collect();
        log::debug!("event=taint-graph-catalog graphs={}", facts.len());
        Self { facts }
    }

    /// The facts of `graph`, when it is a graph the catalog was built from.
    pub(super) fn get(&self, graph: &ControlFlowGraph) -> Option<&GraphFacts> {
        self.facts.get(&identity(graph))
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
