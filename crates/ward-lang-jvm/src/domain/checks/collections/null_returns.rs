//! `null` returned where a collection or an array is due.
use crate::domain::checks::jnodes::simple_name;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const COLLECTIONS: [&str; 20] = [
    "Collection",
    "List",
    "Set",
    "Map",
    "SortedSet",
    "SortedMap",
    "NavigableSet",
    "NavigableMap",
    "Queue",
    "Deque",
    "ArrayList",
    "LinkedList",
    "HashSet",
    "LinkedHashSet",
    "TreeSet",
    "HashMap",
    "LinkedHashMap",
    "TreeMap",
    "Vector",
    "ArrayDeque",
];

fn returns_collection(method: &SyntaxNode) -> bool {
    let written = method
        .children
        .iter()
        .find(|c| c.kind == "typeType" || c.kind == "typeTypeOrVoid")
        .map(text)
        .unwrap_or_default();
    let head = written.split('<').next().unwrap_or(&written);
    written.ends_with(']') || COLLECTIONS.contains(&simple_name(head))
}

fn null_returns<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if matches!(node.kind.as_str(), "lambdaExpression" | "classBody") {
        return;
    }
    if node.kind == "statement" && text(node) == "returnnull;" {
        found.push(node);
        return;
    }
    for child in &node.children {
        null_returns(child, found);
    }
}

/// A method returning a collection or an array that returns `null`.
pub fn return_empty_collection() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::METHOD)
            .into_iter()
            .map(|v| v.node)
            .filter(|m| returns_collection(m))
            .flat_map(|m| {
                let mut found = Vec::new();
                for child in &m.children {
                    null_returns(child, &mut found);
                }
                found
            })
            .map(|s| Hit::at(s.span))
            .collect()
    })
}
