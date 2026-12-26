//! The identifiers of a file classified by their role: a read of a name, or any other place the name is
//! written (a declaration, a parameter, a property key). The classification reads the syntax tree, so
//! the same characters in a string or a comment never count; a file with the name written as `other`
//! more often than its one declaration may bind it again in an inner scope, and the checks that need
//! a sound answer stay silent for that name.

use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// How many of the innermost kinds around a token decide its role.
const ROLE_KINDS: usize = 3;

const IDENTIFIER: &str = "Identifier";
const LISTS: [&str; 4] = ["importStatement", "importFromBlock", "exportModuleItems", "exportFromBlock"];

/// How an identifier token is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A read of a name: an expression, a type name or the class of a `new`.
    Reference,
    /// Any other place the name is written: a declaration, a parameter, a property key.
    Other,
}

/// An identifier token with its role.
pub struct Occurrence {
    /// The name.
    pub name: String,
    /// Where it is written.
    pub span: Span,
    /// How it is used.
    pub role: Role,
    /// Whether the token before it is a dot, which makes it a property.
    pub after_dot: bool,
    /// The text of the token before it.
    pub previous: Option<String>,
    /// The text of the token after it.
    pub next: Option<String>,
}

/// Every identifier of `tree` outside an import or export list, in source order.
pub fn occurrences(tree: &SyntaxNode) -> Vec<Occurrence> {
    let mut found = Vec::new();
    let mut ancestors: Vec<&str> = Vec::new();
    let mut leaves = Vec::new();
    walk(tree, &mut ancestors, &mut leaves);
    for (index, (kinds, node)) in leaves.iter().enumerate() {
        if node.kind != IDENTIFIER || kinds.iter().any(|kind| LISTS.contains(kind)) {
            continue;
        }
        let text = |i: usize| leaves.get(i).map(|(_, leaf)| leaf.fields.get("text").cloned().unwrap_or_default());
        let after_dot = index > 0 && text(index - 1).as_deref() == Some(".");
        found.push(Occurrence {
            name: text(index).unwrap_or_default(),
            span: node.span,
            role: role_of(kinds),
            after_dot,
            previous: index.checked_sub(1).and_then(text),
            next: text(index + 1),
        });
    }
    found
}

fn walk<'t>(node: &'t SyntaxNode, ancestors: &mut Vec<&'t str>, leaves: &mut Vec<(Vec<&'t str>, &'t SyntaxNode)>) {
    if node.kind == "comment" {
        return;
    }
    if node.fields.contains_key("text") {
        leaves.push((ancestors.clone(), node));
    }
    ancestors.push(&node.kind);
    for child in &node.children {
        walk(child, ancestors, leaves);
    }
    ancestors.pop();
}

/// The role from the kinds around a token, outermost first: the token sits under `identifier`.
fn role_of(kinds: &[&str]) -> Role {
    let tail: Vec<&str> = kinds.iter().rev().take(ROLE_KINDS).copied().collect();
    let reference = matches!(tail.as_slice(), ["identifier", "identifierName", "singleExpression", ..])
        || matches!(tail.as_slice(), ["identifier", "typeName", ..] | ["identifier", "namespaceName", "typeName"])
        || matches!(tail.as_slice(), ["identifier", "singleExpression", ..]);
    if reference { Role::Reference } else { Role::Other }
}

/// How many times each name is written as something other than a reference or a property after a dot.
pub fn other_counts(occurrences: &[Occurrence]) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for occurrence in occurrences.iter().filter(|o| o.role == Role::Other && !o.after_dot) {
        *counts.entry(occurrence.name.as_str()).or_insert(0) += 1;
    }
    counts
}
