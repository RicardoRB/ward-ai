//! Synchronization on a lock that other code can reach: a field that is not private, or one a
//! non-private method returns or replaces, and a view of a collection whose backing collection is
//! reachable the same way.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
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
        let Some(field) = holder.child("memberDeclaration").and_then(|m| m.child("fieldDeclaration")) else {
            continue;
        };
        let private = kids(holder, "modifier").iter().any(|m| text(m) == "private");
        let collection = field.child("typeType").is_some_and(is_collection_type);
        for declarator in field.child("variableDeclarators").map(|d| kids(d, "variableDeclarator")).unwrap_or_default() {
            let Some(name) = declarator.child("variableDeclaratorId").map(text) else {
                continue;
            };
            let initializer = declarator.child("variableInitializer").and_then(|i| i.child("expression"));
            fields.insert(name, Field { private, collection, initializer });
        }
    }
    fields
}

/// The name a lock expression stands for when it is a plain name or `this.name`.
fn simple_lock(expression: &SyntaxNode) -> Option<String> {
    match expression.children.as_slice() {
        [only] if only.kind == "primary" => only.child("identifier").map(text),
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
        let method = holder.child("memberDeclaration").and_then(|m| match m.children.first() {
            Some(first) if first.kind == "methodDeclaration" => Some(first),
            Some(first) if first.kind == "genericMethodDeclaration" => first.child("methodDeclaration"),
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
                        && n.child("expression").is_some_and(|e| names_field(e, name))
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
        .filter_map(|n| n.child("identifier").map(text))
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
        .filter_map(|s| s.child("expression").map(|lock| (s, lock, locals.clone())))
        .collect()
}

/// The collection a view call is made on, when the view is `name.keySet()` and its kin.
fn backing_of_view(expression: &SyntaxNode) -> Option<String> {
    let [receiver, dot, call] = expression.children.as_slice() else {
        return None;
    };
    let viewing = dot.kind == "'.'" && call.kind == "methodCall" && call.child("identifier").is_some_and(|i| VIEW_CALLS.contains(&text(i).as_str()));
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
        .find(|d| d.child("variableDeclaratorId").is_some_and(|id| text(id) == name));
    let initializer = match local {
        Some(declarator) => declarator.child("variableInitializer").and_then(|i| i.child("expression")),
        None => fields.get(&name).and_then(|f| f.initializer),
    };
    initializer.and_then(backing_of_view)
}

/// The field a lock names: a candidate field of the lock of a block, given the lock, the fields
/// of its class, the member that holds it and the names the member declares locally.
type LockedField = fn(&SyntaxNode, &BTreeMap<String, Field<'_>>, &SyntaxNode, &BTreeSet<String>) -> Option<String>;

/// The `synchronized` blocks whose lock `locked` resolves to a field other code can reach.
fn reachable_locks(root: &SyntaxNode, locked: LockedField) -> Vec<Hit> {
    let mut hits = Vec::new();
    for class in visits(root, &|k| k == "classDeclaration").into_iter().filter_map(|v| v.node.child("classBody")) {
        let fields = fields_of(class);
        let exposed = exposed_fields(class, &fields);
        for member in kids(class, "classBodyDeclaration") {
            for (statement, lock, locals) in synchronized_in(member) {
                let Some(name) = locked(lock, &fields, member, &locals) else {
                    continue;
                };
                if reachable(&name, &fields, &exposed) {
                    hits.push(Hit::with(statement.span, name));
                }
            }
        }
    }
    hits
}

/// A `synchronized` block on a field that is not private, or that a non-private method returns
/// or replaces.
pub fn unsafe_lock_object() -> FindBoxed {
    Box::new(|root, _| {
        reachable_locks(root, |lock, _, _, locals| simple_lock(lock).filter(|n| !locals.contains(n)))
    })
}

/// A `synchronized` block on a view of a collection that is a field other code can reach.
pub fn unsafe_view_lock() -> FindBoxed {
    Box::new(|root, _| {
        reachable_locks(root, |lock, fields, member, locals| {
            backing_of_lock(lock, fields, member)
                .filter(|b| !locals.contains(b))
                .filter(|b| fields.get(b).is_some_and(|f| f.collection))
        })
    })
}
