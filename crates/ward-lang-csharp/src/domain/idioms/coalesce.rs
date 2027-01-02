//! `coalesce-null-check-statement`: a local declared from a value, and straight after it an `if`
//! without `else` that tests the local against `null` (`== null` or `is null`) and then either
//! assigns the local a new value or throws. `value ?? other` and `value ?? throw ...` say the same.

use super::is_tokens;
use crate::domain::modern::statements_of;
use crate::domain::syntax::tokens;
use crate::domain::modern::{pairs, single_variable, statement};
use crate::domain::syntax::{IF_WITHOUT_ELSE_PARTS, child, is_assignment, sole_descendant};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("coalesce-null-check-statement", coalesce_null_check_statement),
];

#[must_use]
pub fn coalesce_null_check_statement(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    pairs(root, &mut found);
    found.into_iter().filter(|(first, next)| declares_with_value(first).is_some_and(|name| null_check_then_default(next, &name))).map(|(first, _)| first.span).collect()
}

/// The name of the one local a declaration statement declares with an initializer.
fn declares_with_value(first: &SyntaxNode) -> Option<String> {
    if first.kind != "declaration_statement" {
        return None;
    }
    let (name, declarator) = single_variable(first)?;
    child(declarator, "local_variable_initializer").map(|_| name)
}

fn null_check_then_default(next: &SyntaxNode, name: &str) -> bool {
    if next.kind != "if_statement" || next.children.len() != IF_WITHOUT_ELSE_PARTS {
        return false;
    }
    let Some(condition) = child(next, "boolean_expression") else { return false };
    if !(is_tokens(condition, &[name, "==", "null"]) || is_tokens(condition, &[name, "is", "null"])) {
        return false;
    }
    match statements_of(&next.children[4]).as_slice() {
        [only] => only.kind == "throw_statement" || tokens(only).first().is_some_and(|t| t == "throw") || assigns(only, name),
        _ => false,
    }
}

fn assigns(node: &SyntaxNode, name: &str) -> bool {
    let node = statement(node);
    let Some(assignment) = child(node, "statement_expression").and_then(|e| sole_descendant(e, "expression")).filter(|e| is_assignment(e)) else { return false };
    is_tokens(&assignment.children[0], &[name]) && is_tokens(&assignment.children[1], &["="])
}
