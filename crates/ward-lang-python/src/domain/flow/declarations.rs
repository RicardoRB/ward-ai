//! What a body declares or imports with a star.

use super::super::syntax::{is_identifier, text, tokens};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The names a body declares `global` or `nonlocal`, not looking into nested definitions.
#[must_use]
pub fn declared_names(node: &SyntaxNode) -> HashSet<String> {
    let mut names = HashSet::new();
    collect(node, &mut names);
    names
}

fn collect(node: &SyntaxNode, names: &mut HashSet<String>) {
    if node.kind == "funcdef" || node.kind == "classdef" {
        return;
    }
    if node.kind == "global_stmt" || node.kind == "nonlocal_stmt" {
        for token in tokens(node) {
            let word = text(token);
            if is_identifier(word) && word != "global" && word != "nonlocal" {
                names.insert(word.to_owned());
            }
        }
        return;
    }
    for child in &node.children {
        collect(child, names);
    }
}

/// Whether the body has a `from x import *`.
#[must_use]
pub fn has_star_import(node: &SyntaxNode) -> bool {
    node.kind == "import_from" && node.children.iter().any(|child| text(child) == "*")
        || node.children.iter().any(has_star_import)
}
