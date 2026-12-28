//! Names the class of a call's receiver, so a call through a variable, a field or a parameter
//! reaches the method of that class, as `Owner.m(x)` does. The class is the one the receiver was
//! created as, when the frontend recorded it as a `ward:created-as:` annotation of the call, and
//! otherwise the declared type of the receiver. A call is renamed only when that class declares a
//! body for the method that the graphs know and no source, sink or sanitizer entry of the
//! specification already matches the call, so calls to library types keep their own matching.
//!
//! A receiver whose class cannot be decided is followed only when one subtype of its declared type
//! declares the method. A validated use (`what:validator@index`) is renamed the same way, by the
//! validator it names and its `ward:arity:` annotation.

use super::catalog::{GraphCatalog, Quick};
use super::member_lookup::{self, Target, only_implementor};
use super::postings::ClosureDeclarations;
use super::local::LocalMethod;
use super::spec::{Entries, TaintSpec};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSite, FlowSiteKind, FlowName};

const CREATED_AS: &str = "ward:created-as:";
const MARK: &str = "#ward:";
const MARKS: &[&str] = &["member", "returns", "extension", "alias", "static"];
const ARITY: &str = "ward:arity:";

/// The methods the graphs declare, as `owner#name/arity`, and the subtypes of each type.
#[derive(Debug)]
pub(super) enum Known {
    Built { methods: HashSet<Arc<str>, Quick>, subtypes: BTreeMap<String, BTreeSet<String>> },
    /// Read from what each file of the project declares, for the files of a closure.
    Closure(ClosureDeclarations),
}

impl Known {
    /// Whether the method `owner#name/arity` is declared.
    pub(super) fn declares(&self, key: &str) -> bool {
        match self {
            Self::Built { methods, .. } => methods.contains(key),
            Self::Closure(closure) => closure.declares_method(key),
        }
    }

    /// The types declared as direct subtypes of `supertype`.
    pub(super) fn subtypes_of(&self, supertype: &str) -> Vec<String> {
        match self {
            Self::Built { subtypes, .. } => subtypes.get(supertype).into_iter().flatten().cloned().collect(),
            Self::Closure(closure) => closure.subtypes_of(supertype),
        }
    }

    #[cfg(any(test, feature = "verify-shared"))]
    fn snapshot(&self) -> (BTreeSet<String>, BTreeMap<String, BTreeSet<String>>) {
        match self {
            Self::Built { methods, subtypes } => (methods.iter().map(|key| key.to_string()).collect(), subtypes.clone()),
            Self::Closure(closure) => closure.known_snapshot(),
        }
    }
}

#[cfg(any(test, feature = "verify-shared"))]
impl PartialEq for Known {
    fn eq(&self, other: &Self) -> bool {
        self.snapshot() == other.snapshot()
    }
}

/// `graphs` with each call through a receiver of a known class named by that class.
pub(super) fn apply(graphs: &[ControlFlowGraph], known: &Known, spec: &TaintSpec) -> Vec<ControlFlowGraph> {
    graphs.iter().map(|graph| dispatched(graph, known, spec)).collect()
}

/// The methods and subtypes that `graphs` declare.
pub(super) fn known<'g>(graphs: impl Iterator<Item = &'g ControlFlowGraph>, catalog: Option<&GraphCatalog>) -> Known {
    let mut methods = HashSet::default();
    let mut subtypes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for graph in graphs {
        if let Some(facts) = catalog.and_then(|catalog| catalog.get(graph)) {
            methods.extend(facts.external.iter().map(|(key, _)| Arc::clone(key)));
            for (key, value) in &facts.marks {
                subtypes.entry(key.clone()).or_default().insert(value.clone());
            }
            continue;
        }
        if let Some(method) = LocalMethod::signature(graph).filter(|method| !method.owner.is_empty()) {
            methods.insert(Arc::from(format!("{}#{}", method.owner, method.name_key())));
        }
        for (key, value) in declared_marks(graph) {
            subtypes.entry(key).or_default().insert(value);
        }
    }
    Known::Built { methods, subtypes }
}

/// What a mark graph declares, as keys and values of `Known::subtypes_of`: `super:Base` says
/// that the type is a subtype of `Base` (and, under `Type#ward:base`, that `Base` is its base); the
/// marks of `MARKS` give their value under `Type#ward:kind`.
pub(super) fn declared_marks(graph: &ControlFlowGraph) -> Vec<(String, String)> {
    let body = graph.body();
    let Some(at) = body.find(MARK) else {
        return Vec::new();
    };
    let scope = owner(&body[..at]);
    let rest = &body[at + MARK.len()..];
    if let Some(base) = rest.strip_prefix("super:").filter(|_| !scope.is_empty()) {
        return vec![(base.to_owned(), scope.clone()), (format!("{scope}{MARK}base"), base.to_owned())];
    }
    let Some((key, value)) = rest.rsplit_once(':') else {
        return Vec::new();
    };
    if MARKS.contains(&key.split(':').next().unwrap_or(key)) {
        return vec![(format!("{scope}{MARK}{key}"), value.to_owned())];
    }
    Vec::new()
}

fn owner(scope: &str) -> String {
    match scope.split_once(':') {
        Some((package, chain)) if !chain.is_empty() => format!("{package}.{chain}"),
        Some((_, chain)) => chain.to_owned(),
        None => scope.to_owned(),
    }
}

fn dispatched(graph: &ControlFlowGraph, known: &Known, spec: &TaintSpec) -> ControlFlowGraph {
    let caller = LocalMethod::owner_of(graph).unwrap_or_default();
    let mut changed = false;
    let blocks = graph
        .blocks()
        .iter()
        .map(|block| {
            let mut renamed = block.clone();
            for site in &mut renamed.sites {
                changed |= renamed_to(site, &caller, known, spec);
            }
            renamed
        })
        .collect();
    if !changed {
        return graph.clone();
    }
    ControlFlowGraph::new(graph.body(), graph.span(), blocks, graph.entry(), graph.exit())
        .unwrap_or_else(|_| graph.clone())
}

/// Renames a call or a validated use by the class of the method it reaches.
fn renamed_to(site: &mut FlowSite, caller: &str, known: &Known, spec: &TaintSpec) -> bool {
    if !matches!(site.kind, FlowSiteKind::Call | FlowSiteKind::Validated) || matched(site, spec) {
        return false;
    }
    let owner = if member_lookup::asked(site) {
        match member_lookup::target(site, caller, known) {
            Some(Target::Class(owner)) => owner,
            Some(Target::Extension(owner, receiver)) => {
                site.arguments = std::iter::once(receiver).chain(site.arguments.iter().copied()).collect();
                site.receiver_type = Some(FlowName::from(&owner));
                owner
            }
            None => return false,
        }
    } else {
        match owner_of(site, known) {
            Some(owner) => owner,
            None => return false,
        }
    };
    // A summary of the class's method names the class as its receiver, which the declared type of
    // an interface or a base class is not.
    let owner = FlowName::from(owner);
    site.receiver_type = site.receiver_type.as_ref().map(|_| owner.clone());
    site.qualifier = owner;
    true
}

/// The class of the receiver of a call that no member rules ask for.
fn owner_of(site: &FlowSite, known: &Known) -> Option<String> {
    if site.qualifier.is_empty() && site.receiver_type.is_none() {
        return None;
    }
    let key = call_key(site)?;
    if site.qualifier.is_empty() {
        return site
            .receiver_type
            .as_deref()
            .map(str::to_owned)
            .filter(|kind| known.declares(&format!("{kind}#{key}")));
    }
    direct_owner(site, known, &key).or_else(|| site.receiver_type.as_deref().and_then(|declared| only_implementor(known, declared, &key)))
}

/// `name/arity` of the method a site reaches; a validated use without its arity reaches none.
fn call_key(site: &FlowSite) -> Option<String> {
    if site.kind != FlowSiteKind::Validated {
        return Some(LocalMethod::key_of(&site.name, site.arguments.len()));
    }
    let start = site.name.find(':')? + 1;
    let end = site.name.rfind('@').filter(|end| *end >= start)?;
    let arity = site
        .annotations
        .iter()
        .find_map(|annotation| annotation.strip_prefix(ARITY))?
        .parse()
        .ok()?;
    Some(LocalMethod::key_of(&site.name[start..end], arity))
}

fn direct_owner(site: &FlowSite, known: &Known, key: &str) -> Option<String> {
    let created = site
        .annotations
        .iter()
        .find_map(|annotation| annotation.strip_prefix(CREATED_AS).map(str::to_owned));
    let full = created.or_else(|| site.receiver_type.as_deref().map(str::to_owned))?;
    if known.declares(&format!("{full}#{key}")) {
        return Some(full);
    }
    let simple = full.rsplit('.').next().unwrap_or(&full).to_owned();
    known.declares(&format!("{simple}#{key}")).then_some(simple)
}

fn matched(site: &FlowSite, spec: &TaintSpec) -> bool {
    [Entries::Sources, Entries::Sinks, Entries::Sanitizers].into_iter().any(|entries| spec.first(entries, site).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{BasicBlock, Span};

    fn graph(body: &str, sites: Vec<FlowSite>) -> ControlFlowGraph {
        let blocks = vec![
            BasicBlock::plain(0, Vec::new(), Vec::new()),
            BasicBlock::plain(1, Vec::new(), Vec::new()),
        ];
        let mut graph = ControlFlowGraph::new(body, Span::NOWHERE, blocks, 0, 1).unwrap();
        if !sites.is_empty() {
            let mut blocks = graph.blocks().to_vec();
            blocks[0].sites = sites;
            graph = ControlFlowGraph::new(body, Span::NOWHERE, blocks, 0, 1).unwrap();
        }
        graph
    }

    fn call(qualifier: &str, receiver_type: Option<&str>) -> FlowSite {
        FlowSite {
            kind: FlowSiteKind::Call,
            name: "byName".into(),
            qualifier: qualifier.into(),
            receiver_type: receiver_type.map(Into::into),
            annotations: Default::default(),
            arguments: vec![Span::NOWHERE].into(),
            span: Span::NOWHERE,
        }
    }

    fn qualifier_after(site: FlowSite, others: &[ControlFlowGraph]) -> String {
        let mut all = vec![graph("Caller#run(0)", vec![site])];
        all.extend_from_slice(others);
        let renamed = apply(&all, &known(all.iter(), None), &TaintSpec::default());
        renamed[0].blocks()[0].sites[0].qualifier.to_string()
    }

    #[test]
    fn a_call_through_a_receiver_of_a_known_class_names_the_class() {
        let users = graph("Users#byName(1)", Vec::new());
        assert_eq!(qualifier_after(call("users", Some("Users")), std::slice::from_ref(&users)), "Users");
        assert_eq!(qualifier_after(call("users", Some("Other")), &[users]), "users");
    }

    #[test]
    fn a_validated_use_is_renamed_by_its_validator_and_arity() {
        let users = graph("Users#check(1)", Vec::new());
        let validated = |notes: &[&str]| FlowSite {
            kind: FlowSiteKind::Validated,
            name: "path:check@0".into(),
            annotations: notes.iter().map(|note| (*note).into()).collect(),
            arguments: Default::default(),
            ..call("users", Some("Users"))
        };
        let found = std::slice::from_ref(&users);
        assert_eq!(qualifier_after(validated(&["ward:arity:1"]), found), "Users");
        assert_eq!(qualifier_after(validated(&["ward:arity:2"]), found), "users");
        assert_eq!(qualifier_after(validated(&[]), found), "users");
    }

    #[test]
    fn a_call_through_an_interface_names_its_only_implementor() {
        let found = [
            graph("Impl#byName(1)", Vec::new()),
            graph("Impl#ward:super:Port", Vec::new()),
        ];
        assert_eq!(qualifier_after(call("port", Some("Port")), &found), "Impl");
    }

    #[test]
    fn a_bare_call_of_a_typed_receiver_is_renamed_and_a_read_is_not() {
        let users = [graph("Users#byName(1)", Vec::new())];
        assert_eq!(qualifier_after(call("", Some("Users")), &users), "Users");
        let read = FlowSite { kind: FlowSiteKind::MemberRead, ..call("users", Some("Users")) };
        assert_eq!(qualifier_after(read, &users), "users");
    }

    #[test]
    fn a_mark_declares_its_keys_and_values() {
        let marks = |body: &str| declared_marks(&graph(body, Vec::new()));
        let pair = |key: &str, value: &str| (key.to_owned(), value.to_owned());
        assert_eq!(marks("Impl#ward:super:pkg:Port"), [pair("pkg:Port", "Impl"), pair("Impl#ward:base", "pkg:Port")]);
        assert!(marks("#ward:super:Port").is_empty());
        assert_eq!(marks("Web#ward:member:store:Store"), [pair("Web#ward:member:store", "Store")]);
        assert_eq!(marks("Web#ward:returns:make/0:Store"), [pair("Web#ward:returns:make/0", "Store")]);
        assert_eq!(marks("#ward:extension:run/2:Tools|int"), [pair("#ward:extension:run/2", "Tools|int")]);
        assert_eq!(marks("Short#ward:alias:Store"), [pair("Short#ward:alias", "Store")]);
        assert_eq!(marks("#ward:static:Shell"), [pair("#ward:static", "Shell")]);
        assert!(marks("Web#ward:other:x:Store").is_empty());
        assert!(marks("Web#ward:static").is_empty());
        assert!(marks("Web#run(1)").is_empty());
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_known_methods_and_subtypes_compare_by_what_they_declare() {
        let found = [graph("Impl#byName(1)", Vec::new()), graph("Impl#ward:super:Port", Vec::new())];
        let same = known(found.iter(), None);
        assert_eq!(same.snapshot(), (set(&["Impl#byName/1"]), BTreeMap::from([("Impl#ward:base".to_owned(), set(&["Port"])), ("Port".to_owned(), set(&["Impl"]))])));
        assert!(same == known(found.iter(), None));
        assert!(same != known(found[..1].iter(), None), "no subtype");
        assert!(same != known(found[1..].iter(), None), "no method");
        assert!(known(std::iter::empty(), None) == known(std::iter::empty(), None));
    }
}
