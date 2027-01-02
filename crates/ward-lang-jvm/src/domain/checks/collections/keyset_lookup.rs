//! A loop over the keys of a map that looks the value of each key up again.
//!
//! The key is the loop variable, a local that copies or casts it, or, for keys that are strings,
//! the `toString()` of either. A name that was given another value before the lookup is no longer
//! the key.
use crate::domain::checks::bindings::{plain_name, unwrapped};
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::jsyntax::is_assignment;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";
const DECLARATOR_ID: &str = "variableDeclaratorId";
const STRING: [&str; 2] = ["String", "java.lang.String"];

/// A `for` over `map.keySet()` whose body calls `map.get` with the key.
pub fn keyset_lookup() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|kind| kind == "statement")
            .into_iter()
            .filter(|visit| looks_up_keys(root, visit.node))
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

/// The parts of `for (T key : map.keySet()) body`.
struct Loop<'a> {
    written_type: String,
    key: String,
    map: String,
    body: &'a SyntaxNode,
}

fn each_loop(statement: &SyntaxNode) -> Option<Loop<'_>> {
    statement.children.iter().find(|child| child.kind == "'for'")?;
    let each = statement.child("forControl")?.child("enhancedForControl")
        .or_else(|| statement.child("enhancedForControl"))?;
    let over = each.child(EXPRESSION)?;
    let [receiver, dot, call] = over.children.as_slice() else {
        return None;
    };
    if dot.kind != "'.'" || text(call) != "keySet()" {
        return None;
    }
    Some(Loop {
        written_type: each.child("typeType").map(text).unwrap_or_default(),
        key: text(each.child(DECLARATOR_ID)?),
        map: plain_name(receiver)?,
        body: statement.children.last()?,
    })
}

fn looks_up_keys(root: &SyntaxNode, statement: &SyntaxNode) -> bool {
    let Some(each) = each_loop(statement) else {
        return false;
    };
    let written: Vec<(usize, String)> = all_descendants(each.body)
        .into_iter()
        .filter(|node| is_assignment(node))
        .filter_map(|node| Some((node.span.start_offset(), plain_name(node.children.first()?)?)))
        .collect();
    let holds = |name: &str, at: usize| !written.iter().any(|(before, to)| *before < at && to == name);
    let keys = copies(&each, &holds);
    let strings = STRING.contains(&each.written_type.as_str()) || string_keys(root, &each.map);
    all_descendants(each.body).into_iter().any(|node| {
        let at = node.span.start_offset();
        let is_key = |value: &SyntaxNode| {
            plain_name(unwrapped(value)).is_some_and(|name| keys.contains(&name) && holds(&name, at))
        };
        holds(&each.map, at)
            && got(node, &each.map).is_some_and(|argument| {
                is_key(argument) || strings && converted(unwrapped(argument)).is_some_and(is_key)
            })
    })
}

/// The argument of `map.get(argument)`, when `node` is that call.
fn got<'a>(node: &'a SyntaxNode, map: &str) -> Option<&'a SyntaxNode> {
    if node.kind != EXPRESSION {
        return None;
    }
    let [receiver, dot, call] = node.children.as_slice() else {
        return None;
    };
    if dot.kind != "'.'" || plain_name(receiver).as_deref() != Some(map) {
        return None;
    }
    if call.kind != "methodCall" || call.child("identifier").map(text).as_deref() != Some("get") {
        return None;
    }
    let list = call.child("arguments")?.child("expressionList")?;
    match kids(list, EXPRESSION).as_slice() {
        [only] => Some(only),
        _ => None,
    }
}

/// The receiver of `receiver.toString()`.
fn converted(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let [receiver, dot, call] = expression.children.as_slice() else {
        return None;
    };
    (dot.kind == "'.'" && text(call) == "toString()").then_some(receiver)
}

/// The loop variable and the locals of the body that start as a copy or a cast of it.
fn copies(each: &Loop<'_>, holds: &dyn Fn(&str, usize) -> bool) -> BTreeSet<String> {
    let mut keys = BTreeSet::from([each.key.clone()]);
    for node in all_descendants(each.body) {
        let Some((name, value)) = declared(node) else {
            continue;
        };
        let at = value.span.start_offset();
        if plain_name(unwrapped(value)).is_some_and(|from| keys.contains(&from) && holds(&from, at)) {
            keys.insert(name);
        }
    }
    keys
}

/// The name and first value of one declared local.
fn declared(node: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    match node.kind.as_str() {
        "variableDeclarator" => Some((
            text(node.child(DECLARATOR_ID)?),
            node.child("variableInitializer")?.child(EXPRESSION)?,
        )),
        "localVariableDeclaration" => Some((
            text(node.child("identifier").or_else(|| node.child(DECLARATOR_ID))?),
            node.child(EXPRESSION)?,
        )),
        _ => None,
    }
}

/// Whether every declaration of `map` in the file writes `String` as its first type argument.
fn string_keys(root: &SyntaxNode, map: &str) -> bool {
    let mut found = visits(root, &|kind| {
        matches!(kind, "fieldDeclaration" | "formalParameter" | "localVariableDeclaration")
    })
    .into_iter()
    .filter(|visit| {
        all_descendants(visit.node)
            .into_iter()
            .any(|node| node.kind == DECLARATOR_ID && text(node) == map)
    })
    .map(|visit| visit.node.child("typeType").map(text).unwrap_or_default())
    .peekable();
    found.peek().is_some() && found.all(|written| STRING.iter().any(|key| written.contains(&format!("<{key},"))))
}
