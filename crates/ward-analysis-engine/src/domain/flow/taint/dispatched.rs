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
use super::postings::ClosureDeclarations;
use super::local::LocalMethod;
use super::spec::{Entries, TaintSpec};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSite, FlowSiteKind};

const CREATED_AS: &str = "ward:created-as:";
const SUPER_MARK: &str = "#ward:super:";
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
            if let Some((supertype, subtype)) = &facts.subtype {
                subtypes.entry(supertype.clone()).or_default().insert(subtype.clone());
            }
            continue;
        }
        if let Some(method) = LocalMethod::signature(graph).filter(|method| !method.owner.is_empty()) {
            methods.insert(Arc::from(format!("{}#{}", method.owner, method.name_key())));
        }
        if let Some((supertype, subtype)) = subtype_of(graph) {
            subtypes.entry(supertype).or_default().insert(subtype);
        }
    }
    Known::Built { methods, subtypes }
}

pub(super) fn subtype_of(graph: &ControlFlowGraph) -> Option<(String, String)> {
    let body = graph.body();
    let mark = body.find(SUPER_MARK).filter(|mark| *mark > 0)?;
    Some((body[mark + SUPER_MARK.len()..].to_owned(), owner(&body[..mark])))
}

fn owner(scope: &str) -> String {
    match scope.split_once(':') {
        Some((package, chain)) if !chain.is_empty() => format!("{package}.{chain}"),
        Some((_, chain)) => chain.to_owned(),
        None => scope.to_owned(),
    }
}

fn dispatched(graph: &ControlFlowGraph, known: &Known, spec: &TaintSpec) -> ControlFlowGraph {
    let mut changed = false;
    let blocks = graph
        .blocks()
        .iter()
        .map(|block| {
            let mut renamed = block.clone();
            for site in &mut renamed.sites {
                if let Some(owner) = owner_of(site, known, spec) {
                    // A summary of the class's method names the class as its receiver, which the
                    // declared type of an interface or a base class is not.
                    site.receiver_type = site.receiver_type.as_ref().map(|_| owner.clone());
                    site.qualifier = owner;
                    changed = true;
                }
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

/// The class a call or a validated use is renamed to.
fn owner_of(site: &FlowSite, known: &Known, spec: &TaintSpec) -> Option<String> {
    if !matches!(site.kind, FlowSiteKind::Call | FlowSiteKind::Validated)
        || site.qualifier.is_empty() && site.receiver_type.is_none()
        || matched(site, spec)
    {
        return None;
    }
    let key = call_key(site)?;
    if site.qualifier.is_empty() {
        return site
            .receiver_type
            .clone()
            .filter(|kind| known.declares(&format!("{kind}#{key}")));
    }
    direct_owner(site, known, &key).or_else(|| only_implementor(site, known, &key))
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
    let full = created.or_else(|| site.receiver_type.clone())?;
    if known.declares(&format!("{full}#{key}")) {
        return Some(full);
    }
    let simple = full.rsplit('.').next().unwrap_or(&full).to_owned();
    known.declares(&format!("{simple}#{key}")).then_some(simple)
}

fn only_implementor(site: &FlowSite, known: &Known, key: &str) -> Option<String> {
    let declared = site.receiver_type.as_ref()?;
    let mut found = BTreeSet::new();
    let mut pending = vec![declared.clone()];
    while let Some(next) = pending.pop() {
        for sub in known.subtypes_of(&next) {
            if found.insert(sub.clone()) {
                pending.push(sub);
            }
        }
    }
    let owners: Vec<String> = found
        .into_iter()
        .filter(|owner| known.declares(&format!("{owner}#{key}")))
        .collect();
    match owners.as_slice() {
        [only] => Some(only.clone()),
        _ => None,
    }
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
            name: "byName".to_owned(),
            qualifier: qualifier.to_owned(),
            receiver_type: receiver_type.map(str::to_owned),
            annotations: Vec::new(),
            arguments: vec![Span::NOWHERE],
            span: Span::NOWHERE,
        }
    }

    fn qualifier_after(site: FlowSite, others: &[ControlFlowGraph]) -> String {
        let mut all = vec![graph("Caller#run(0)", vec![site])];
        all.extend_from_slice(others);
        let renamed = apply(&all, &known(all.iter(), None), &TaintSpec::default());
        renamed[0].blocks()[0].sites[0].qualifier.clone()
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
            name: "path:check@0".to_owned(),
            annotations: notes.iter().map(|note| (*note).to_owned()).collect(),
            arguments: Vec::new(),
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

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_known_methods_and_subtypes_compare_by_what_they_declare() {
        let found = [graph("Impl#byName(1)", Vec::new()), graph("Impl#ward:super:Port", Vec::new())];
        let same = known(found.iter(), None);
        assert_eq!(same.snapshot(), (set(&["Impl#byName/1"]), BTreeMap::from([("Port".to_owned(), set(&["Impl"]))])));
        assert!(same == known(found.iter(), None));
        assert!(same != known(found[..1].iter(), None), "no subtype");
        assert!(same != known(found[1..].iter(), None), "no method");
        assert!(known(std::iter::empty(), None) == known(std::iter::empty(), None));
    }
}
