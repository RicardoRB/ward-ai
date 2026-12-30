//! `Mutex<bool>` that a `Condvar` waits on, which has no atomic form: the mutex whose guard a `wait` of the file
//! takes, the one in a tuple with its `Condvar`, or else the only mutex beside one.
use super::declared_paths::is_standard;
use crate::domain::trees::{all, child, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const DECLARATIONS: [&str; 5] = ["struct_", "function_", "enumeration", "typeAlias", "staticItem"];
const WAITS: [&str; 4] = ["wait", "wait_while", "wait_timeout", "wait_timeout_while"];
/// The nodes that give a `Mutex<bool>` below them its name.
const NAMED: [&str; 3] = ["structField", "functionParam", "staticItem"];

/// The path segments of the `Mutex<bool>`s of the file that a `Condvar` goes with.
pub fn beside_condvar(root: &SyntaxNode) -> Vec<Span> {
    if !is_standard(root, "Condvar") {
        return Vec::new();
    }
    let mut waited = BTreeSet::new();
    waited_on(root, root, &mut waited);
    let shared = has_condvar(root);
    let mut found = Vec::new();
    visit(root, &waited, shared, &mut found);
    found
}

fn visit(node: &SyntaxNode, waited: &Waited, file_has_condvar: bool, found: &mut Vec<Span>) {
    let is_static = node.kind == "staticItem";
    if DECLARATIONS.contains(&node.kind.as_str()) && (has_condvar(node) || is_static && file_has_condvar) {
        excuse(node, waited, found);
        return;
    }
    node.children.iter().for_each(|c| visit(c, waited, file_has_condvar, found));
}

/// What the `wait` calls of the file say: whether there is one, and the names of the mutexes they wait on.
type Waited = BTreeSet<Option<String>>;

fn excuse(declaration: &SyntaxNode, waited: &Waited, found: &mut Vec<Span>) {
    let mut tuples = Vec::new();
    every(declaration, "tupleType", &mut tuples);
    for tuple in tuples.into_iter().filter(|tuple| has_condvar(tuple)) {
        found.extend(mutexes(tuple).iter().map(|m| m.span));
    }
    let mut named = Vec::new();
    for kind in NAMED {
        every(declaration, kind, &mut named);
    }
    for one in &named {
        let name = child(one, "identifier").map(text).or_else(|| {
            all(one, "identifierPattern").first().and_then(|p| child(p, "identifier")).map(text)
        });
        if waited.contains(&name) {
            found.extend(mutexes(one).iter().map(|m| m.span));
        }
    }
    let all_mutexes = mutexes(declaration);
    if waited.is_empty() && all_mutexes.len() == 1 && segments(declaration, "Mutex<").len() == 1 {
        found.extend(all_mutexes.iter().map(|m| m.span));
    }
}

fn mutexes(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    segments(node, "Mutex<bool>")
}

/// The path segments below `node` that start with `written`.
fn segments<'a>(node: &'a SyntaxNode, written: &str) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    every(node, "typePathSegment", &mut found);
    found.retain(|segment| text(segment).starts_with(written));
    found
}

fn every<'a>(node: &'a SyntaxNode, kind: &str, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        found.push(node);
    }
    node.children.iter().for_each(|c| every(c, kind, found));
}

fn has_condvar(node: &SyntaxNode) -> bool {
    let mut names = Vec::new();
    every(node, "identifier", &mut names);
    names.iter().any(|name| text(name) == "Condvar")
}

/// For each `wait(guard)` of the file, the name of the mutex the guard is of, or `None` when the file does not say.
fn waited_on(node: &SyntaxNode, root: &SyntaxNode, found: &mut Waited) {
    let method = child(node, "pathExprSegment").map(text);
    if node.kind == "expression" && method.is_some_and(|m| WAITS.contains(&m.as_str())) {
        let guard = child(node, "callParams").and_then(|args| child(args, "expression"));
        if let Some(guard) = guard {
            found.insert(locked(&text(guard)).or_else(|| guard_of(root, &text(guard))));
        }
    }
    node.children.iter().for_each(|c| waited_on(c, root, found));
}

/// The last name before `.lock()`.
fn locked(value: &str) -> Option<String> {
    let (before, _) = value.split_once(".lock()")?;
    let name = before.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next()?;
    (!name.is_empty()).then(|| name.to_owned())
}

/// The mutex of the `let guard = mutex.lock()` of the file.
fn guard_of(root: &SyntaxNode, guard: &str) -> Option<String> {
    let mut lets = Vec::new();
    every(root, "letStatement", &mut lets);
    lets.into_iter()
        .filter(|one| {
            child(one, "patternNoTopAlt")
                .is_some_and(|p| all(p, "identifier").iter().any(|name| text(name) == guard))
        })
        .find_map(|one| child(one, "expression").and_then(|value| locked(&text(value))))
}
