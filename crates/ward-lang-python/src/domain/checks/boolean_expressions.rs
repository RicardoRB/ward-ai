//! Checks of `and` / `or` operands: repeated `isinstance` calls, constant operands and a name beside its negation.
use crate::domain::syntax::BINARY_PARTS;
use super::batch14::parse_call;
use super::helpers::{is_token, of_kinds, unwrap_any};
use super::resolved_calls::no_splat;
use super::statements::words;
use super::support::Hit;
use crate::domain::syntax::is_identifier;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

fn operands<'t>(node: &'t SyntaxNode, operator: &str) -> Vec<&'t SyntaxNode> {
    if node.children.len() < BINARY_PARTS {
        return Vec::new();
    }
    node.children.iter().filter(|c| !is_token(c, operator)).collect()
}

/// `isinstance(x, A) or isinstance(x, B)`, which one `isinstance(x, (A, B))` states.
#[must_use]
pub fn duplicate_isinstance_call(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["or_test"])
        .into_iter()
        .filter(|v| {
            let mut seen = BTreeSet::new();
            operands(v.node, "or").into_iter().filter_map(|o| parse_call(unwrap_any(o))).any(|call| {
                call.path == ["isinstance"] && call.arguments.len() == 2 && no_splat(&call) && !seen.insert(call.arguments[0].concat())
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn has_operand(node: &SyntaxNode, operator: &str, literal: &str) -> bool {
    operands(node, operator).into_iter().any(|o| words(o) == [literal])
}

/// `x and False`, which is always false.
#[must_use]
pub fn expr_and_false(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["and_test"])
        .into_iter()
        .filter(|v| has_operand(v.node, "and", "False"))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// `x or True`, which is always true.
#[must_use]
pub fn expr_or_true(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["or_test"])
        .into_iter()
        .filter(|v| has_operand(v.node, "or", "True"))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn name_and_its_negation(node: &SyntaxNode, operator: &str) -> bool {
    let parts: Vec<Vec<String>> = operands(node, operator).into_iter().map(words).collect();
    parts.iter().any(|name| {
        matches!(name.as_slice(), [only] if is_identifier(only) && !matches!(only.as_str(), "True" | "False" | "None"))
            && parts.iter().any(|other| other.len() == 2 && other[0] == "not" && other[1] == name[0])
    })
}

/// `x and not x`, which is always false.
#[must_use]
pub fn expr_and_not_expr(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["and_test"])
        .into_iter()
        .filter(|v| name_and_its_negation(v.node, "and"))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// `x or not x`, which is always true.
#[must_use]
pub fn expr_or_not_expr(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["or_test"])
        .into_iter()
        .filter(|v| name_and_its_negation(v.node, "or"))
        .map(|v| Hit::at(v.node.span))
        .collect()
}
