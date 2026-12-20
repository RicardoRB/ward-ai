//! Proves that a method gives a non-null value only for a key of a collection that holds keys of
//! the program only, as 0.12.x's `MemberCollections`, `MemberReturns` and `CollectionLocals` do.
//!
//! The method returns `null` on every path except inside `if (C.has(p))`, where `p` is its one
//! parameter and `C` a local assigned once from `await getter()` and used only to call `has`,
//! `get`, `keys`, `values`, `entries` and `set` on. The getter returns the one collection `V` that
//! its file writes to; every call of the getter in the project assigns its result to a local used
//! the same way, so no code holds `V` but through those calls; and the key of every `set` call
//! through `V` or one of those locals carries no taint of the specification. The frontend marks the
//! returns of the bodies with `<returned>`.
//!
//! shortcut: the callers of the getter are the calls named like it in the graphs given, and a
//! getter passed as a value or imported under another name is not followed; upgrade when a project
//! hands its collections out through function values.

use super::entry::TaintEntry;
use super::file;
use super::guarded_calls;
use super::local::LocalMethod;
use super::member_lookups::{assignments, RETURNED};
use super::returns;
use super::spans;
use super::spec::TaintSpec;
use crate::domain::regex::JavaRegex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{AccessKind, ControlFlowGraph, FlowSite, FlowSiteKind, SyntaxNode, VariableAccess};

const SET: &str = "set";
const TEXT: &str = "text";
const USES: [&str; 6] = ["has", "get", "keys", "values", "entries", "set"];

static INITIALIZER: LazyLock<Option<JavaRegex>> = LazyLock::new(|| {
    JavaRegex::new(r"^(?:const|let|var)([A-Za-z_$][\w$]*)(?::[^=]+)?=(?:await)?(?:[\w$]+\.)*([\w$]+)\(\);?$").ok()
});

/// Whether `method` gives a value only for a key of a collection of keys of the program.
pub(super) fn holds(
    method: &LocalMethod,
    methods: &BTreeMap<String, LocalMethod>,
    universe: &[ControlFlowGraph],
    spec: &TaintSpec,
) -> bool {
    let Some((_, member)) = member(method).filter(|_| method.arity == 1) else {
        return false;
    };
    let Some(getter) = getter(method, &member, methods) else {
        return false;
    };
    let Some(collection) = returned(&getter.graph) else {
        return false;
    };
    let Some(mut written) = callers_hold(getter, universe) else {
        return false;
    };
    written.insert(collection);
    written.insert(member);
    keys_of_program(&written, universe, spec)
}

/// The one method that the call initializing `local` reaches, when there is exactly one.
fn getter<'a>(method: &LocalMethod, local: &str, methods: &'a BTreeMap<String, LocalMethod>) -> Option<&'a LocalMethod> {
    let graph = &method.graph;
    let calls: Vec<&FlowSite> = sites(graph)
        .filter(|site| site.kind == FlowSiteKind::Call && site.arguments.is_empty())
        .filter(|site| initialized(graph, site).as_deref() == Some(local))
        .collect();
    let [call] = calls.as_slice() else {
        return None;
    };
    let reached: Vec<&LocalMethod> = methods.values().filter(|other| guarded_calls::calls(other, call)).collect();
    match reached.as_slice() {
        [one] => Some(one),
        _ => None,
    }
}

/// The locals that every call of the getter in the graphs assigns its result to, when each call
/// does only that; `None` when a call hands the collection on.
fn callers_hold(getter: &LocalMethod, universe: &[ControlFlowGraph]) -> Option<BTreeSet<String>> {
    let mut aliases = BTreeSet::new();
    for graph in universe {
        for site in sites(graph).filter(|site| site.kind == FlowSiteKind::Call && site.name == getter.name) {
            aliases.insert(initialized(graph, site)?);
        }
    }
    Some(aliases)
}

/// Whether no key written through one of the names carries taint in the graphs of the project: the
/// collection itself and the locals that hold it.
fn keys_of_program(names: &BTreeSet<String>, universe: &[ControlFlowGraph], spec: &TaintSpec) -> bool {
    let writes = names
        .iter()
        .map(|name| TaintEntry::new(FlowSiteKind::Call, SET, None, Some(name.clone()), vec![0]))
        .collect();
    let checked = TaintSpec::new(spec.sources.clone(), writes, spec.sanitizers.clone(), spec.propagators.clone());
    file::run_without_members(universe, &checked).is_empty()
}

/// The parameter and the collection that every non-null return of the body depends on.
pub(super) fn member(method: &LocalMethod) -> Option<(String, String)> {
    let graph = &method.graph;
    let marks = marks(graph);
    let members: Vec<&FlowSite> = marks.iter().copied().filter(|mark| kind(mark) == "member").collect();
    let parameters = method.parameters();
    let pairs: BTreeSet<(&str, &str)> = members.iter().map(|mark| (mark.qualifier.as_str(), annotation(mark, 1))).collect();
    let only = covered(graph, &marks) && marks.iter().all(|mark| matches!(kind(mark), "member" | "null"));
    let first = members.first()?;
    (parameters.len() == method.arity
        && only
        && pairs.len() == 1
        && parameters.contains(&first.qualifier)
        && assignments(graph, &first.qualifier) == 1)
        .then(|| (first.qualifier.clone(), annotation(first, 1).to_owned()))
}

/// The collection that every return of the getter gives back, when they all give the same one.
fn returned(graph: &ControlFlowGraph) -> Option<String> {
    let marks = marks(graph);
    let names: BTreeSet<&str> = marks
        .iter()
        .map(|mark| if kind(mark) == "collection" { mark.qualifier.as_str() } else { "" })
        .collect();
    let name = names.iter().next().copied()?;
    (names.len() == 1 && !name.is_empty() && covered(graph, &marks)).then(|| name.to_owned())
}

fn sites(graph: &ControlFlowGraph) -> impl Iterator<Item = &FlowSite> {
    graph.blocks().iter().flat_map(|block| block.sites.iter())
}

fn marks(graph: &ControlFlowGraph) -> Vec<&FlowSite> {
    sites(graph).filter(|site| site.name == RETURNED).collect()
}

fn annotation(mark: &FlowSite, index: usize) -> &str {
    mark.annotations.get(index).map_or("", String::as_str)
}

fn kind(mark: &FlowSite) -> &str {
    annotation(mark, 0)
}

/// Whether every return statement of the body carries a mark, and there is at least one.
fn covered(graph: &ControlFlowGraph, marks: &[&FlowSite]) -> bool {
    let returns: Vec<&SyntaxNode> = graph
        .blocks()
        .iter()
        .flat_map(|block| block.nodes.iter())
        .filter(|node| returns::is_return_statement(node))
        .collect();
    !returns.is_empty() && returns.iter().all(|node| marks.iter().any(|mark| mark.span == node.span))
}

/// The local that the call initializes as a whole (`const x = await getter()`), when it keeps no
/// reference to the value: assigned once, captured by no nested body, and read only to call `has`,
/// `get`, `keys`, `values`, `entries` or `set` on, to read `.size`, or to test `instanceof`.
pub(super) fn initialized(graph: &ControlFlowGraph, call: &FlowSite) -> Option<String> {
    let pattern = INITIALIZER.as_ref()?;
    graph.blocks().iter().find_map(|block| {
        let node = spans::node_containing(block, call.span)?;
        let statement = pattern.whole_captures(&text(node))?;
        let local = statement.get(1)?;
        (statement.get(2) == Some(call.name.as_str()) && closed_uses(graph, local)).then(|| local.to_owned())
    })
}

fn closed_uses(graph: &ControlFlowGraph, name: &str) -> bool {
    let accesses: Vec<&VariableAccess> = graph
        .blocks()
        .iter()
        .flat_map(|block| block.accesses.iter())
        .filter(|access| access.name == name)
        .collect();
    assignments(graph, name) == 1
        && accesses.iter().all(|access| access.kind != AccessKind::Capture)
        && accesses.iter().filter(|access| access.kind == AccessKind::Read).all(|read| plain_use(graph, read))
}

fn plain_use(graph: &ControlFlowGraph, read: &VariableAccess) -> bool {
    let after = following(graph, read);
    match after.as_slice() {
        [first, ..] if first == "instanceof" => true,
        [dot, member, open, ..] => dot == "." && (member == "size" || USES.contains(&member.as_str()) && open == "("),
        _ => false,
    }
}

/// How many tokens that follow a read are kept.
const FOLLOWING_TOKENS: usize = 3;

/// The texts of the tokens that follow the read in its statement, up to three.
fn following(graph: &ControlFlowGraph, read: &VariableAccess) -> Vec<String> {
    for block in graph.blocks() {
        if let Some(node) = spans::node_containing(block, read.span) {
            let mut leaves = Vec::new();
            collect(node, &mut leaves);
            if let Some(index) = leaves.iter().position(|leaf| leaf.span == read.span) {
                return leaves[index + 1..leaves.len().min(index + 1 + FOLLOWING_TOKENS)]
                    .iter()
                    .map(|leaf| leaf.fields.get(TEXT).cloned().unwrap_or_default())
                    .collect();
            }
        }
    }
    Vec::new()
}

fn collect<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.children.is_empty() {
        found.push(node);
    }
    for child in &node.children {
        collect(child, found);
    }
}

fn text(node: &SyntaxNode) -> String {
    if node.children.is_empty() {
        return node.fields.get(TEXT).cloned().unwrap_or_default();
    }
    node.children.iter().map(text).collect()
}
