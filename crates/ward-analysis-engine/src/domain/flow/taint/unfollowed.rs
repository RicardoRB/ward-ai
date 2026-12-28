//! Calls that the analysis does not follow into: a call of a method the project declares whose
//! body the analysis cannot read marks the flow through it as assumed.

use super::catalog::{GraphCatalog, Quick};
use super::postings::ClosureDeclarations;
use super::shared::Reused;
use super::local::{LocalMethod, Signature};
use super::own_calls;
use super::spans::contains;
use super::spec::TaintSpec;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, Span, STARTS_AT};

/// The annotation that marks a call as not followed.
pub(super) const MARK: &str = "ward:unfollowed";

/// The reasons the flow of the read at `span` inside `within` is assumed: the first not-followed
/// call in `within` that takes the read in an argument.
pub(super) fn through(block: &BasicBlock, within: Span, span: Span) -> Vec<String> {
    block
        .sites
        .iter()
        .filter(|site| site.annotations.iter().any(|a| a == MARK))
        .filter(|site| contains(within, site.span))
        .find(|site| site.arguments.iter().any(|arg| contains(*arg, span)))
        .map(|site| {
            let name = if site.qualifier.is_empty() {
                site.name.clone()
            } else {
                format!("{}.{}", site.qualifier, site.name)
            };
            vec![format!("the call {name} is not followed")]
        })
        .unwrap_or_default()
}

/// The methods (`name/arity`) and the owners (full and simple names) that a set of graphs declares.
#[derive(Debug)]
pub(super) enum Declared {
    Built { methods: HashSet<Arc<str>, Quick>, owners: HashSet<Arc<str>, Quick> },
    /// Read from what each file of the project declares, for the files of a closure.
    Closure(ClosureDeclarations),
}

impl Declared {
    /// Whether a method `name/arity` is declared.
    pub(super) fn has_method(&self, key: &str) -> bool {
        match self {
            Self::Built { methods, .. } => methods.contains(key),
            Self::Closure(closure) => closure.declares_name(key),
        }
    }

    /// Whether `owner` declares the method `name/arity`; an empty owner stands for a function that no
    /// type or module owns.
    pub(super) fn has_member(&self, owner: &str, name_key: &str) -> bool {
        let key = format!("{owner}#{name_key}");
        match self {
            Self::Built { owners, .. } => owners.contains(key.as_str()),
            Self::Closure(closure) => if owner.is_empty() { closure.declares_owner(&key) } else { closure.declares_method(&key) },
        }
    }

    /// Whether a type is declared, by its full or its simple name.
    pub(super) fn has_owner(&self, owner: &str) -> bool {
        match self {
            Self::Built { owners, .. } => owners.contains(owner),
            Self::Closure(closure) => closure.declares_owner(owner),
        }
    }

    #[cfg(any(test, feature = "verify-shared"))]
    fn snapshot(&self) -> (BTreeSet<String>, BTreeSet<String>) {
        match self {
            Self::Built { methods, owners } => (methods.iter().map(|key| key.to_string()).collect(), owners.iter().map(|key| key.to_string()).collect()),
            Self::Closure(closure) => closure.declared_snapshot(),
        }
    }

    pub(super) fn of<'g>(graphs: impl Iterator<Item = &'g ControlFlowGraph>, catalog: Option<&GraphCatalog>) -> Self {
        let (held, rest): (Vec<_>, Vec<_>) = graphs.partition(|graph| catalog.is_some_and(|catalog| catalog.get(graph).is_some()));
        let (mut methods, mut owners) = Self::parsed(rest.into_iter());
        for facts in held.iter().filter_map(|graph| catalog.and_then(|catalog| catalog.get(graph))) {
            methods.extend(facts.declared.iter().cloned());
            owners.extend(facts.owners.iter().cloned());
            owners.extend(facts.external.iter().map(|(key, _)| Arc::clone(key)));
        }
        Self::Built { methods, owners }
    }

    fn parsed<'g>(graphs: impl Iterator<Item = &'g ControlFlowGraph>) -> (HashSet<Arc<str>, Quick>, HashSet<Arc<str>, Quick>) {
        let parsed: Vec<Signature> = graphs.filter_map(LocalMethod::signature).collect();
        (
            parsed.iter().map(|signature| Arc::from(signature.name_key())).collect(),
            parsed.iter().flat_map(owner_keys).collect(),
        )
    }
}

#[cfg(any(test, feature = "verify-shared"))]
impl PartialEq for Declared {
    fn eq(&self, other: &Self) -> bool {
        self.snapshot() == other.snapshot()
    }
}

/// What a method adds to the owners: its type by both names and `owner#name/arity`, or only
/// `#name/arity` when nothing owns it.
pub(super) fn owner_keys(method: &Signature) -> Vec<Arc<str>> {
    let member = Arc::from(format!("{}#{}", method.owner, method.name_key()));
    if method.owner.is_empty() {
        return vec![member];
    }
    vec![Arc::from(method.owner.as_str()), Arc::from(simple_name(&method.owner)), member]
}

/// What marks the unfollowed calls of a file.
pub(super) struct Unfollowed<'a> {
    declared: &'a Declared,
    followed: BTreeMap<String, BTreeSet<String>>,
    reached: Option<&'a BTreeMap<String, BTreeSet<String>>>,
    spec: &'a TaintSpec,
}

impl<'a> Unfollowed<'a> {
    /// The marks for a file whose bodies and related bodies declare `declared`, whose read methods
    /// are `methods`.
    /// The qualifiers of the reached methods are read from `reused`.
    pub(super) fn of(declared: &'a Declared, methods: &BTreeMap<String, LocalMethod>, spec: &'a TaintSpec, reused: Option<&'a Reused<'a>>) -> Self {
        let mut followed: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (index, method) in methods.values().enumerate() {
            if reused.is_some_and(|reused| reused.at[index].is_some()) {
                continue;
            }
            followed
                .entry(LocalMethod::key_of(&method.name, method.arity))
                .or_default()
                .extend(method.qualifiers());
        }
        Self { declared, followed, reached: reused.map(|reused| &reused.facts.followed), spec }
    }

    /// The marks for graphs that declare `declared`, whose read methods have the qualifiers
    /// `followed`, by `name/arity`.
    pub(super) fn over(declared: &'a Declared, followed: &'a BTreeMap<String, BTreeSet<String>>, spec: &'a TaintSpec) -> Self {
        Self { declared, followed: BTreeMap::new(), reached: Some(followed), spec }
    }

    /// The graph with each call of a method the project declares marked (see `own_calls`).
    pub(super) fn marked_own(&self, graph: &ControlFlowGraph) -> ControlFlowGraph {
        own_calls::apply(graph, self.declared)
    }

    /// The graph with each unfollowed call marked.
    pub(super) fn apply(&self, graph: &ControlFlowGraph) -> ControlFlowGraph {
        // a graph with no call to mark is shared, not copied
        if !graph.blocks().iter().flat_map(|block| block.sites.iter()).any(|site| self.is_unfollowed(site)) {
            return graph.clone();
        }
        let blocks: Vec<BasicBlock> = graph
            .blocks()
            .iter()
            .map(|block| BasicBlock {
                sites: block.sites.iter().map(|site| self.marked(site)).collect(),
                ..block.clone()
            })
            .collect();
        ControlFlowGraph::new(
            graph.body(),
            graph.span(),
            blocks,
            graph.entry(),
            graph.exit(),
        )
        .unwrap_or_else(|_| graph.clone())
    }

    fn marked(&self, site: &FlowSite) -> FlowSite {
        if !self.is_unfollowed(site) {
            return site.clone();
        }
        let mut annotations = site.annotations.clone();
        annotations.push(MARK.to_owned());
        FlowSite {
            annotations,
            ..site.clone()
        }
    }

    fn is_unfollowed(&self, site: &FlowSite) -> bool {
        if site.kind != FlowSiteKind::Call || site.annotations.iter().any(|a| a == MARK) {
            return false;
        }
        let key = LocalMethod::key_of(&site.name, site.arguments.len());
        self.declared.has_method(&key)
            && site
                .receiver_type
                .as_deref()
                .is_none_or(|type_| self.is_project_type(type_))
                && !self.starts_outside(site)
                && !self.matched(site)
                && ![Some(&self.followed), self.reached]
                .into_iter()
                .flatten()
                .any(|followed| followed.get(&key).is_some_and(|qualifiers| qualifiers.contains(&site.qualifier)))
    }

    fn matched(&self, site: &FlowSite) -> bool {
        self.spec.matches_any(site)
    }

    /// Whether the receiver of `site` is reached from a name that is no type of the project.
    fn starts_outside(&self, site: &FlowSite) -> bool {
        let start = site.annotations.iter().find_map(|a| a.strip_prefix(STARTS_AT));
        site.receiver_type.is_none() && start.is_some_and(|start| !self.is_project_type(start))
    }

    fn is_project_type(&self, type_: &str) -> bool {
        self.declared.has_owner(type_) || self.declared.has_owner(simple_name(type_))
    }
}

pub(super) fn simple_name(type_: &str) -> &str {
    type_.rsplit('.').next().unwrap_or(type_)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn graph(body: &str, sites: Vec<FlowSite>) -> ControlFlowGraph {
        let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        blocks[0].sites = sites;
        ControlFlowGraph::new(body, Span::NOWHERE, blocks, 0, 1).unwrap()
    }

    fn call(name: &str, receiver_type: Option<&str>) -> FlowSite {
        FlowSite {
            kind: FlowSiteKind::Call,
            name: name.to_owned(),
            qualifier: String::new(),
            receiver_type: receiver_type.map(str::to_owned),
            annotations: Vec::new(),
            arguments: vec![Span::NOWHERE],
            span: Span::NOWHERE,
        }
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn declared() -> Declared {
        Declared::of(std::iter::once(&graph("com.acme.Helper#help(1)", Vec::new())), None)
    }

    fn marked(declared: &Declared, site: FlowSite) -> bool {
        let spec = TaintSpec::default();
        let unfollowed = Unfollowed::of(declared, &BTreeMap::new(), &spec, None);
        let result = unfollowed.apply(&graph("Caller#run(0)", vec![site]));
        result.blocks()[0].sites[0].annotations.iter().any(|note| note == MARK)
    }

    #[test]
    fn what_a_set_of_graphs_declares_is_asked_by_method_and_by_owner() {
        let declared = declared();
        assert!(declared.has_method("help/1") && !declared.has_method("help/2") && !declared.has_method("other/1"));
        assert!(declared.has_owner("com.acme.Helper") && declared.has_owner("Helper") && !declared.has_owner("Other"));
        assert!(declared.has_member("com.acme.Helper", "help/1") && !declared.has_member("Helper", "help/1") && !declared.has_member("", "help/1"));
        assert_eq!(declared.snapshot(), (set(&["help/1"]), set(&["com.acme.Helper", "Helper", "com.acme.Helper#help/1"])));
        assert!(declared == Declared::of(std::iter::once(&graph("com.acme.Helper#help(1)", Vec::new())), None));
        assert!(declared != Declared::of(std::iter::once(&graph("com.acme.Helper#help(2)", Vec::new())), None), "another method");
        assert!(declared != Declared::of(std::iter::once(&graph("com.acme.Other#help(1)", Vec::new())), None), "another owner");
    }

    #[test]
    fn a_call_of_a_declared_method_is_marked_unless_its_receiver_is_not_a_project_type() {
        let declared = declared();
        assert!(marked(&declared, call("help", None)));
        assert!(marked(&declared, call("help", Some("com.acme.Helper"))), "by the full name");
        assert!(marked(&declared, call("help", Some("other.pkg.Helper"))), "by the simple name");
        assert!(marked(&declared, call("help", Some("Helper"))));
        assert!(!marked(&declared, call("help", Some("lib.Other"))), "a library type");
        assert!(!marked(&declared, call("unknown", None)), "a method nobody declares");
        let from = |start: &str| FlowSite { annotations: vec![format!("{STARTS_AT}{start}")], ..call("help", None) };
        assert!(!marked(&declared, from("Bundle")), "a chain from a type of a library");
        assert!(marked(&declared, from("Helper")), "a chain from a type of the project");
        assert!(!marked(&declared, FlowSite { kind: FlowSiteKind::Parameter, ..call("help", None) }), "only a call is marked");
    }
}
