//! `equals` without `hashCode`, and the reverse.
use crate::domain::checks::jnodes::{is_object, name, parameter_types};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

const CONTAINERS: [&str; 4] = [
    "classBody",
    "classBodyDeclaration",
    "memberDeclaration",
    "enumBodyDeclarations",
];

/// The methods of a type with the member declaration that holds each.
fn type_methods<'a>(
    node: &'a SyntaxNode,
    scope: Option<&'a SyntaxNode>,
    out: &mut Vec<(Option<&'a SyntaxNode>, &'a SyntaxNode)>,
) {
    let here = if node.kind == "classBodyDeclaration" {
        Some(node)
    } else {
        scope
    };
    for child in &node.children {
        if child.kind == members::METHOD {
            out.push((here, child));
        } else if CONTAINERS.contains(&child.kind.as_str()) {
            type_methods(child, here, out);
        }
    }
}

fn find_method<'a>(
    all: &[(Option<&'a SyntaxNode>, &'a SyntaxNode)],
    wanted: &str,
    with_object: bool,
) -> Option<(Option<&'a SyntaxNode>, &'a SyntaxNode)> {
    all.iter().copied().find(|(_, method)| {
        let types = parameter_types(method);
        name(method) == wanted
            && if with_object {
                types.len() == 1 && is_object(&types[0])
            } else {
                types.is_empty()
            }
    })
}

/// A type that declares `equals(Object)` without `hashCode()` or the other way round.
pub fn equals_hash_code(kinds: BTreeSet<String>, at_type: bool) -> FindBoxed {
    let kinds: BTreeSet<String> = if kinds.is_empty() {
        ["classDeclaration", "enumDeclaration", "recordDeclaration"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect()
    } else {
        kinds
    };
    Box::new(move |root, _| {
        let mut found = Vec::new();
        for visit in visits(root, &|k| kinds.contains(k)) {
            let mut all = Vec::new();
            type_methods(visit.node, None, &mut all);
            let equals = find_method(&all, "equals", true);
            let hash_code = find_method(&all, "hashCode", false);
            if equals.is_some() == hash_code.is_some() {
                continue;
            }
            if at_type {
                found.push(Hit::at(visit.node.span));
            } else if let Some((scope, method)) = equals.or(hash_code) {
                found.push(Hit::at(scope.unwrap_or(method).span));
            }
        }
        found
    })
}
