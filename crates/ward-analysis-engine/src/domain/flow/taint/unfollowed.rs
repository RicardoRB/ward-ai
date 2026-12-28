//! Calls that the analysis does not follow into: a call of a method the project declares whose
//! body the analysis cannot read marks the flow through it as assumed.

use super::catalog::{GraphCatalog, GraphFacts, Quick};
use super::postings::ClosureDeclarations;
use super::shared::Reused;
use super::local::{LocalMethod, Signature};
use super::own_calls;
use super::spans::contains;
use super::spec::TaintSpec;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, Span, ON_VALUE};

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
                site.name.to_string()
            } else {
                format!("{}.{}", site.qualifier, site.name)
            };
            vec![format!("the call {name} is not followed")]
        })
        .unwrap_or_default()
}

/// Keys of one kind.
type Keys = HashSet<Arc<str>, Quick>;

/// The methods (`name/arity`), the owners (full and simple names) and the members (`owner#name/arity`)
/// that a set of graphs declares. An owner may hold a `#` itself, so the names of owners and the member
/// keys are kept apart, never told apart by their characters.
#[derive(Debug)]
pub(super) enum Declared {
    Built { methods: Keys, owners: Keys, members: Keys },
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
            Self::Built { members, .. } => members.contains(key.as_str()),
            Self::Closure(closure) => if owner.is_empty() { closure.declares_free(&key) } else { closure.declares_method(&key) },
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
    fn snapshot(&self) -> [BTreeSet<String>; 3] {
        match self {
            Self::Built { methods, owners, members } => [methods, owners, members].map(|keys| keys.iter().map(|key| key.to_string()).collect()),
            Self::Closure(closure) => closure.declared_snapshot(),
        }
    }

    pub(super) fn of<'g>(graphs: impl Iterator<Item = &'g ControlFlowGraph>, catalog: Option<&GraphCatalog>) -> Self {
        let mut found = Sets::default();
        for graph in graphs {
            match catalog.and_then(|catalog| catalog.get(graph)) {
                Some(facts) => found.add_held(facts),
                None => LocalMethod::signature(graph).iter().for_each(|signature| found.add_parsed(signature)),
            }
        }
        Self::Built { methods: found.methods, owners: found.owners, members: found.members }
    }
}

/// The keys that graphs declare, as they are collected.
#[derive(Default)]
struct Sets {
    methods: Keys,
    owners: Keys,
    members: Keys,
}

impl Sets {
    fn add_parsed(&mut self, signature: &Signature) {
        self.methods.insert(Arc::from(signature.name_key()));
        self.owners.extend(owner_names(signature));
        self.members.insert(member_key(signature));
    }

    fn add_held(&mut self, facts: &GraphFacts) {
        self.methods.extend(facts.declared.iter().cloned());
        self.owners.extend(facts.owners.iter().cloned());
        self.members.extend(facts.external.iter().map(|(key, _)| Arc::clone(key)));
        self.members.extend(facts.free.iter().cloned());
    }
}

#[cfg(any(test, feature = "verify-shared"))]
impl PartialEq for Declared {
    fn eq(&self, other: &Self) -> bool {
        self.snapshot() == other.snapshot()
    }
}

/// The names of the type or module that owns a method, full and simple; none when nothing owns it.
pub(super) fn owner_names(method: &Signature) -> Vec<Arc<str>> {
    if method.owner.is_empty() {
        return Vec::new();
    }
    vec![Arc::from(method.owner.as_str()), Arc::from(simple_name(&method.owner))]
}

/// `owner#name/arity`, or `#name/arity` when nothing owns the method.
pub(super) fn member_key(method: &Signature) -> Arc<str> {
    Arc::from(format!("{}#{}", method.owner, method.name_key()))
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
        annotations.push(MARK.into());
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
            && self.may_be_the_projects(site)
            && !self.matched(site)
            && ![Some(&self.followed), self.reached]
                .into_iter()
                .flatten()
                .any(|followed| followed.get(&key).is_some_and(|qualifiers| qualifiers.contains(site.qualifier.as_str())))
    }

    fn matched(&self, site: &FlowSite) -> bool {
        self.spec.matches_any(site)
    }

    /// Whether what `site` calls may be a method of the project: its receiver is of a type of the
    /// project, or nothing says what it is of. A value of unknown type is one only when a
    /// declaration of it gives a type of the project.
    fn may_be_the_projects(&self, site: &FlowSite) -> bool {
        if let Some(type_) = site.receiver_type.as_deref() {
            return self.is_project_type(type_);
        }
        let mut declared = site.annotations.iter().filter_map(|a| a.strip_prefix(ON_VALUE)).peekable();
        declared.peek().is_none() || declared.any(|type_| self.is_project_type(type_))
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
    use super::super::test_graphs::{call, graph};
    use super::*;

    fn typed(name: &str, receiver_type: Option<&str>) -> FlowSite {
        FlowSite { receiver_type: receiver_type.map(Into::into), ..call(name) }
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
        assert_eq!(declared.snapshot(), [set(&["help/1"]), set(&["com.acme.Helper", "Helper"]), set(&["com.acme.Helper#help/1"])]);
        assert!(declared == Declared::of(std::iter::once(&graph("com.acme.Helper#help(1)", Vec::new())), None));
        assert!(declared != Declared::of(std::iter::once(&graph("com.acme.Helper#help(2)", Vec::new())), None), "another method");
        assert!(declared != Declared::of(std::iter::once(&graph("com.acme.Other#help(1)", Vec::new())), None), "another owner");
    }

    #[test]
    fn a_call_of_a_declared_method_is_marked_unless_its_receiver_is_not_a_project_type() {
        let declared = declared();
        assert!(marked(&declared, typed("help", None)));
        assert!(marked(&declared, typed("help", Some("com.acme.Helper"))), "by the full name");
        assert!(marked(&declared, typed("help", Some("other.pkg.Helper"))), "by the simple name");
        assert!(marked(&declared, typed("help", Some("Helper"))));
        assert!(!marked(&declared, typed("help", Some("lib.Other"))), "a library type");
        assert!(!marked(&declared, typed("unknown", None)), "a method nobody declares");
        let on = |declared: &str| FlowSite { annotations: vec![format!("{ON_VALUE}{declared}")].into(), ..typed("help", None) };
        assert!(!marked(&declared, on("")), "a value that nothing says the type of");
        assert!(!marked(&declared, on("lib.Other")), "a value declared of a library type");
        assert!(marked(&declared, on("Helper")), "a value declared of a type of the project");
        assert!(!marked(&declared, FlowSite { kind: FlowSiteKind::Parameter, ..typed("help", None) }), "only a call is marked");
    }

    /// `tls.options.pick(x)` after `import * as tls from "./tls"`: the receiver is the object of the
    /// other module, and `pick` is a method that only another file declares.
    #[test]
    fn a_call_on_an_object_of_a_module_is_marked_when_the_declarations_come_from_the_catalog() {
        let bodies = ["src/tls#options#check(1)", "src/other#pick(1)"].map(|body| graph(body, Vec::new()));
        let catalog = GraphCatalog::of(&bodies);
        for declared in [Declared::of(bodies.iter(), None), Declared::of(bodies.iter(), Some(&catalog))] {
            assert!(marked(&declared, typed("pick", Some("src/tls#options"))), "{declared:?}");
        }
    }
}
