//! Names that a function binds.
use super::Found;
use crate::domain::trees::{child, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The most one-letter names a function binds before the names are hard to tell apart.
const MOST_SINGLE_CHAR_NAMES: usize = 4;

/// A function that binds more than four distinct one-letter names.
pub(crate) fn many_single_char_names(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    if node.kind == "function_" {
        let mut names = Vec::new();
        collect(node, &mut names);
        names.sort();
        names.dedup();
        if names.len() > MOST_SINGLE_CHAR_NAMES {
            found.push(Found::unsure(node.span));
        }
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// The one-letter lowercase names bound below `node`, without those of nested functions.
fn collect(node: &SyntaxNode, names: &mut Vec<String>) {
    for member in &node.children {
        if member.kind == "function_" {
            continue;
        }
        if member.kind == "identifierPattern" {
            names.extend(child(member, "identifier").map(text).filter(|n| is_single(n)));
        }
        collect(member, names);
    }
}

fn is_single(name: &str) -> bool {
    name.len() == 1 && name.chars().all(|c| c.is_ascii_lowercase())
}
