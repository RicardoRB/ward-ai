//! `pattern-matching-over-as-or-is-check`: three spellings that a pattern says better.
//! 1. `T x = e as U;` and then an `if` that tests `x` against `null` first;
//! 2. `(e as U)?.Member`, a member read through `?.` on an `as` expression;
//! 3. `if (v is U) { T x = (U)v; ... }`, a cast of the value the `is` check just tested.

use super::is_tokens;
use crate::domain::modern::statements_of;
use crate::domain::syntax::tokens;
use crate::domain::modern::{pairs, single_variable};
use crate::domain::syntax::{IF_BODY_INDEX, child, sole_descendant};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("pattern-matching-over-as-or-is-check", pattern_matching_over_as_or_is_check),
];

/// The pieces of `value as T` and `value is T`, in children or in tokens: the operand, the operator and the type.
const OPERATOR_FORM_PARTS: usize = 3;

/// The pieces of `(e as T)`: the parentheses around the expression.
const PARENTHESIZED_PARTS: usize = 3;

/// The pieces of a null test `name != null`: the name, the operator and `null`.
const NULL_TEST_TOKENS: usize = 3;

#[must_use]
pub fn pattern_matching_over_as_or_is_check(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    let mut neighbours = Vec::new();
    pairs(root, &mut neighbours);
    found.extend(neighbours.into_iter().filter(|(first, next)| as_then_null_check(first, next)).map(|(first, _)| first.span));
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    if conditional_access_on_as(node) || is_then_cast(node) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, found));
}

fn as_expression(node: &SyntaxNode) -> Option<&SyntaxNode> {
    sole_descendant(node, "operator_expression").filter(|e| e.children.len() == OPERATOR_FORM_PARTS && tokens(&e.children[1]) == ["as"])
}

fn as_then_null_check(first: &SyntaxNode, next: &SyntaxNode) -> bool {
    if first.kind != "declaration_statement" || next.kind != "if_statement" {
        return false;
    }
    let Some((name, declarator)) = single_variable(first) else { return false };
    let Some(initializer) = child(declarator, "local_variable_initializer") else { return false };
    let Some(condition) = child(next, "boolean_expression") else { return false };
    let head = tokens(condition);
    as_expression(initializer).is_some() && head.len() >= NULL_TEST_TOKENS && head[0] == name && ["!=", "=="].contains(&head[1].as_str()) && head[2] == "null" && head.get(NULL_TEST_TOKENS).is_none_or(|t| t == "&&" || t == "||")
}

/// `(e as T)?.Member`.
fn conditional_access_on_as(node: &SyntaxNode) -> bool {
    let [inner, question, dot, _member] = node.children.as_slice() else { return false };
    node.kind == "primary_expression" && is_tokens(question, &["?"]) && is_tokens(dot, &["."]) && sole_descendant(inner, "parenthesized_expression").is_some_and(|p| p.children.len() == PARENTHESIZED_PARTS && as_expression(&p.children[1]).is_some())
}

/// `if (v is T) { var x = (T)v; ... }` with `v` a plain name.
fn is_then_cast(node: &SyntaxNode) -> bool {
    if node.kind != "if_statement" {
        return false;
    }
    let (Some(condition), Some(body)) = (child(node, "boolean_expression"), node.children.get(IF_BODY_INDEX)) else { return false };
    let head = tokens(condition);
    if head.len() < OPERATOR_FORM_PARTS || head[1] != "is" || head.iter().any(|t| ["&&", "||", "!", "and", "or", "not"].contains(&t.as_str())) {
        return false;
    }
    let (value, ty) = (&head[0], &head[2..]);
    let Some(first) = statements_of(body).into_iter().next() else { return false };
    let Some((_, declarator)) = single_variable(first) else { return false };
    let Some(initializer) = child(declarator, "local_variable_initializer") else { return false };
    let mut expected = vec!["(".to_owned()];
    expected.extend(ty.iter().cloned());
    expected.extend([")".to_owned(), value.clone()]);
    tokens(initializer) == expected && first.kind == "declaration_statement"
}
