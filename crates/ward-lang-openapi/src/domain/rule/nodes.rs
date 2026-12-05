//! Walks the nodes of a document the way a JSONPath does: each with the key it sits under.
use crate::domain::document::{DocNode, OpenApiDocument};
use std::collections::HashSet;

/// A node and the key, or the index, it is written under; the root has an empty key.
pub(super) struct Located<'a> {
    pub key: String,
    pub node: &'a DocNode,
    pub path: Vec<String>,
}

/// Every node reachable from `start`, `start` included, each once, in file order, with every
/// reference read as its target.
///
/// shortcut: a node reached through two references is visited once, where Spectral visits it once
/// per path; upgrade when a rule must report it per path.
pub(super) fn resolved<'a>(document: &'a OpenApiDocument, start: &'a DocNode) -> Vec<Located<'a>> {
    walk(Some(document), start)
}

/// Every node of the file of `start` below it, `start` included, references kept.
pub(super) fn raw(start: &DocNode) -> Vec<Located<'_>> {
    walk(None, start)
}

fn read<'a>(document: Option<&'a OpenApiDocument>, node: &'a DocNode) -> &'a DocNode {
    document.map_or(node, |owner| owner.resolve(node))
}

fn walk<'a>(document: Option<&'a OpenApiDocument>, start: &'a DocNode) -> Vec<Located<'a>> {
    let mut found = Vec::new();
    let mut seen: HashSet<&DocNode> = HashSet::new();
    let mut stack = vec![Located {
        key: String::new(),
        node: read(document, start),
        path: Vec::new(),
    }];
    while let Some(current) = stack.pop() {
        if !seen.insert(current.node) {
            continue;
        }
        let mut below = children(document, &current);
        below.reverse();
        stack.extend(below);
        found.push(current);
    }
    found
}

fn children<'a>(document: Option<&'a OpenApiDocument>, parent: &Located<'a>) -> Vec<Located<'a>> {
    let child = |key: String, node: &'a DocNode| {
        let mut path = parent.path.clone();
        path.push(key.clone());
        Located {
            key,
            node: read(document, node),
            path,
        }
    };
    let mut below: Vec<Located<'a>> = parent
        .node
        .entries
        .iter()
        .map(|entry| child(entry.key.clone(), &entry.value))
        .collect();
    below.extend(
        parent
            .node
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| child(index.to_string(), item)),
    );
    below
}

/// The nodes below `start`, itself excluded, written under `key`.
pub(super) fn named<'a>(
    document: &'a OpenApiDocument,
    start: &'a DocNode,
    key: &str,
) -> Vec<&'a DocNode> {
    let own = document.resolve(start);
    resolved(document, start)
        .into_iter()
        .filter(|located| located.node != own && located.key == key)
        .map(|located| located.node)
        .collect()
}
