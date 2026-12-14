//! Synchronization on a lock that other code can reach: a field that is not private, or one a
//! non-private method returns or replaces, and a view of a collection whose backing collection is
//! reachable the same way.
use super::jnodes::{kid, kids};
use super::support::{FindBoxed, Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const VIEW_CALLS: [&str; 12] = [
    "keySet", "values", "entrySet", "subList", "subSet", "subMap", "headSet", "headMap", "tailSet", "tailMap",
    "descendingKeySet", "navigableKeySet",
];
const COLLECTION_SUFFIXES: [&str; 8] = ["Map", "Set", "List", "Collection", "Queue", "Deque", "Multimap", "Multiset"];
const ASSIGNMENT: &str = "'='";

/// A field of the class a check looks at.
struct Field<'a> {
    private: bool,
    collection: bool,
    initializer: Option<&'a SyntaxNode>,
}

/// The nodes under `node` that belong to its own class: nested class bodies are left out.
fn own_nodes<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if child.kind != "classBody" {
            out.push(child);
            own_nodes(child, out);
        }
    }
}

fn is_collection_type(declared: &SyntaxNode) -> bool {
    let written = text(declared);
    let raw = written.split('<').next().unwrap_or(&written);
    COLLECTION_SUFFIXES.iter().any(|suffix| raw.ends_with(suffix))
}

fn fields_of(body: &SyntaxNode) -> BTreeMap<String, Field<'_>> {
    let mut fields = BTreeMap::new();
    for holder in kids(body, "classBodyDeclaration") {
        let Some(field) = kid(holder, "memberDeclaration").and_then(|m| kid(m, "fieldDeclaration")) else {
            continue;
        };
        let private = kids(holder, "modifier").iter().any(|m| text(m) == "private");
        let collection = kid(field, "typeType").is_some_and(is_collection_type);
        for declarator in kid(field, "variableDeclarators").map(|d| kids(d, "variableDeclarator")).unwrap_or_default() {
            let Some(name) = kid(declarator, "variableDeclaratorId").map(text) else {
                continue;
            };
            let initializer = kid(declarator, "variableInitializer").and_then(|i| kid(i, "expression"));
            fields.insert(name, Field { private, collection, initializer });
        }
    }
    fields
}

/// The name a lock expression stands for when it is a plain name or `this.name`.
fn simple_lock(expression: &SyntaxNode) -> Option<String> {
    match expression.children.as_slice() {
        [only] if only.kind == "primary" => kid(only, "identifier").map(text),
        [receiver, dot, member] if text(receiver) == "this" && dot.kind == "'.'" && member.kind == "identifier" => {
            Some(text(member))
        }
        _ => None,
    }
}

fn names_field(expression: &SyntaxNode, name: &str) -> bool {
    simple_lock(expression).is_some_and(|found| found == name)
}

/// The fields a non-private method of the class returns or assigns, so other code reaches them.
fn exposed_fields(body: &SyntaxNode, fields: &BTreeMap<String, Field<'_>>) -> BTreeSet<String> {
    let mut exposed = BTreeSet::new();
    for holder in kids(body, "classBodyDeclaration") {
        let method = kid(holder, "memberDeclaration").and_then(|m| match m.children.first() {
            Some(first) if first.kind == "methodDeclaration" => Some(first),
            Some(first) if first.kind == "genericMethodDeclaration" => kid(first, "methodDeclaration"),
            _ => None,
        });
        let Some(method) = method.filter(|_| !kids(holder, "modifier").iter().any(|m| text(m) == "private")) else {
            continue;
        };
        let mut nodes = Vec::new();
        own_nodes(method, &mut nodes);
        for name in fields.keys() {
            let reached = nodes.iter().any(|n| match n.kind.as_str() {
                "statement" => {
                    n.children.first().is_some_and(|c| c.kind == "'return'")
                        && kid(n, "expression").is_some_and(|e| names_field(e, name))
                }
                "expression" => {
                    matches!(n.children.as_slice(), [target, op, _] if op.kind == ASSIGNMENT && names_field(target, name))
                }
                _ => false,
            });
            if reached {
                exposed.insert(name.clone());
            }
        }
    }
    exposed
}

fn reachable(name: &str, fields: &BTreeMap<String, Field<'_>>, exposed: &BTreeSet<String>) -> bool {
    fields.get(name).is_some_and(|f| !f.private || exposed.contains(name))
}

/// The `synchronized (lock)` statements of a member with the lock expression, unless a local name
/// hides what the lock names.
fn synchronized_in(member: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode, BTreeSet<String>)> {
    let mut nodes = Vec::new();
    own_nodes(member, &mut nodes);
    let locals: BTreeSet<String> = nodes
        .iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .filter_map(|n| kid(n, "identifier").map(text))
        .chain(
            nodes
                .iter()
                .filter(|n| n.kind == "lambdaParameters")
                .flat_map(|n| all_descendants(n).into_iter().filter(|d| d.kind == "identifier").map(text)),
        )
        .collect();
    nodes
        .into_iter()
        .filter(|n| n.kind == "statement" && n.children.first().is_some_and(|c| c.kind == "'synchronized'"))
        .filter_map(|s| kid(s, "expression").map(|lock| (s, lock, locals.clone())))
        .collect()
}

/// A `synchronized` block on a field that is not private, or that a non-private method returns
/// or replaces.
pub fn unsafe_lock_object() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in visits(root, &|k| k == "classDeclaration").into_iter().filter_map(|v| kid(v.node, "classBody")) {
            let fields = fields_of(class);
            let exposed = exposed_fields(class, &fields);
            for member in kids(class, "classBodyDeclaration") {
                for (statement, lock, locals) in synchronized_in(member) {
                    let Some(name) = simple_lock(lock).filter(|n| !locals.contains(n)) else {
                        continue;
                    };
                    if reachable(&name, &fields, &exposed) {
                        hits.push(Hit::with(statement.span, name));
                    }
                }
            }
        }
        hits
    })
}

/// The collection a view call is made on, when the view is `name.keySet()` and its kin.
fn backing_of_view(expression: &SyntaxNode) -> Option<String> {
    let [receiver, dot, call] = expression.children.as_slice() else {
        return None;
    };
    let viewing = dot.kind == "'.'" && call.kind == "methodCall" && kid(call, "identifier").is_some_and(|i| VIEW_CALLS.contains(&text(i).as_str()));
    (viewing).then(|| simple_lock(receiver)).flatten()
}

/// The backing collection of the lock of a `synchronized` block: the lock is a view call, or a
/// field or local that a view call initializes.
fn backing_of_lock(lock: &SyntaxNode, fields: &BTreeMap<String, Field<'_>>, member: &SyntaxNode) -> Option<String> {
    if let Some(backing) = backing_of_view(lock) {
        return Some(backing);
    }
    let name = simple_lock(lock)?;
    let mut nodes = Vec::new();
    own_nodes(member, &mut nodes);
    let local = nodes
        .iter()
        .filter(|n| n.kind == "variableDeclarator")
        .find(|d| kid(d, "variableDeclaratorId").is_some_and(|id| text(id) == name));
    let initializer = match local {
        Some(declarator) => kid(declarator, "variableInitializer").and_then(|i| kid(i, "expression")),
        None => fields.get(&name).and_then(|f| f.initializer),
    };
    initializer.and_then(backing_of_view)
}

/// A `synchronized` block on a view of a collection that is a field other code can reach.
pub fn unsafe_view_lock() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in visits(root, &|k| k == "classDeclaration").into_iter().filter_map(|v| kid(v.node, "classBody")) {
            let fields = fields_of(class);
            let exposed = exposed_fields(class, &fields);
            for member in kids(class, "classBodyDeclaration") {
                for (statement, lock, locals) in synchronized_in(member) {
                    let backing = backing_of_lock(lock, &fields, member).filter(|b| !locals.contains(b));
                    let Some(backing) = backing.filter(|b| fields.get(b).is_some_and(|f| f.collection)) else {
                        continue;
                    };
                    if reachable(&backing, &fields, &exposed) {
                        hits.push(Hit::with(statement.span, backing));
                    }
                }
            }
        }
        hits
    })
}
