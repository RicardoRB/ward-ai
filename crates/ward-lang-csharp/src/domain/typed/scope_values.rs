//! What the security rules that follow a value through the locals of one body share: the bodies of a
//! tree, the nodes of a body without the bodies nested in it, and the values a local is given by its
//! declaration or by a later assignment. A name is followed as written; nothing here resolves it.

use crate::domain::syntax::{child, is_assignment, name_text, text};
use ward_analysis_api::domain::ir::SyntaxNode;

use super::library::core;

/// The nodes that start a body of their own, which a method is analysed without.
pub(super) const SCOPES: [&str; 4] = ["method_declaration", "constructor_declaration", "accessor_declaration", "local_function_declaration"];

/// Every body of the tree, nested ones included.
pub(super) fn scopes(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect(root, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if SCOPES.contains(&node.kind.as_str()) {
        found.push(node);
    }
    node.children.iter().for_each(|c| collect(c, found));
}

/// Calls `visit` on every node of the body `scope`, leaving out the bodies nested in it.
pub(super) fn walk<'a>(scope: &'a SyntaxNode, visit: &mut dyn FnMut(&'a SyntaxNode)) {
    visit(scope);
    scope.children.iter().for_each(|c| inside(c, visit));
}

fn inside<'a>(node: &'a SyntaxNode, visit: &mut dyn FnMut(&'a SyntaxNode)) {
    if SCOPES.contains(&node.kind.as_str()) {
        return;
    }
    visit(node);
    node.children.iter().for_each(|c| inside(c, visit));
}

/// The statements and expressions after which a later value may or may not have been given.
const CONDITIONAL: [&str; 9] = [
    "if_statement",
    "while_statement",
    "do_statement",
    "for_statement",
    "foreach_statement",
    "switch_statement",
    "try_statement",
    "conditional_expression",
    "switch_expression",
];

/// The local names of the body with each value they are given, by declaration or by assignment, in source order.
/// A value given outside every branch and loop replaces the values given before it.
pub(super) fn assigned_values(scope: &SyntaxNode) -> Vec<(String, Vec<&SyntaxNode>)> {
    let mut found: Vec<(String, Vec<&SyntaxNode>)> = Vec::new();
    given(scope, false, &mut found);
    found
}

fn given<'a>(node: &'a SyntaxNode, branching: bool, found: &mut Vec<(String, Vec<&'a SyntaxNode>)>) {
    let value = if node.kind == "local_variable_declarator" {
        child(node, "local_variable_initializer").map(|initializer| (name_text(node), initializer))
    } else if is_assignment(node) && text(&node.children[1]) == "=" && is_name(&text(&node.children[0])) {
        Some((text(&node.children[0]), &node.children[2]))
    } else {
        None
    };
    if let Some((name, value)) = value {
        record(found, name, value, branching);
    }
    let inside = branching || CONDITIONAL.contains(&node.kind.as_str());
    for c in node.children.iter().filter(|c| !SCOPES.contains(&c.kind.as_str())) {
        given(c, inside, found);
    }
}

fn record<'a>(found: &mut Vec<(String, Vec<&'a SyntaxNode>)>, name: String, value: &'a SyntaxNode, branching: bool) {
    match found.iter_mut().find(|(known, _)| *known == name) {
        Some((_, values)) if branching => values.push(value),
        Some((_, values)) => *values = vec![value],
        None => found.push((name, vec![value])),
    }
}

/// The expression a local initializer or an assigned value holds, without its wrappers.
pub(super) fn value_of(node: &SyntaxNode) -> &SyntaxNode {
    match node.children.as_slice() {
        [only] if node.kind == "local_variable_initializer" => core(only),
        _ => core(node),
    }
}

fn is_name(written: &str) -> bool {
    !written.is_empty() && written.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
