//! Whether a content type is one of the values the file writes, so that it is HTML only if the file
//! says so, which the literal itself shows.

use super::chain::{Chain, Link, sole_chain};
use super::values::Values;
use crate::domain::syntax::{child, children, has_token};
use ward_analysis_api::domain::ir::SyntaxNode;

/// How many names or methods a value is followed through.
const DEPTH: usize = 4;

/// Whether every value of `expression` is a literal, a `MediaTypeNames` member or absent.
pub fn is_written(expression: &SyntaxNode, values: &Values) -> bool {
    written(expression, values, DEPTH)
}

fn written(node: &SyntaxNode, values: &Values, depth: usize) -> bool {
    let mut current = node;
    while current.children.len() == 1 && current.kind != "primary_expression" {
        current = &current.children[0];
    }
    if is_literal(current) {
        return true;
    }
    match current.kind.as_str() {
        "conditional_expression" => children(current, "expression").all(|arm| written(arm, values, depth)),
        "operator_expression" if has_token(current, "??") => current.children.iter().filter(|c| c.kind != "??").all(|c| written(c, values, depth)),
        "operator_expression" if has_token(current, "throw") => true,
        "shift_expression" if has_token(current, "switch") => switch_arms(current).all(|arm| written(arm, values, depth)),
        _ => sole_chain(current).is_some_and(|chain| chain_written(&chain, values, depth)),
    }
}

/// A string or `null` literal.
fn is_literal(node: &SyntaxNode) -> bool {
    let mut current = node;
    while current.children.len() == 1 {
        current = &current.children[0];
    }
    current.children.is_empty() && matches!(current.kind.as_str(), "String_Literal" | "Raw_String_Literal" | "null")
}

fn switch_arms(switch: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    child(switch, "switch_expression_arms").into_iter().flat_map(|arms| children(arms, "switch_expression_arm")).filter_map(|arm| child(arm, "switch_expression_arm_expression"))
}

/// A name, a `MediaTypeNames` member or a call of a method of this file.
fn chain_written(chain: &Chain, values: &Values, depth: usize) -> bool {
    if chain.names("MediaTypeNames") {
        return true;
    }
    let Some(root) = chain.root_name() else { return false };
    match chain.links.as_slice() {
        [] => !values.parameters.contains(&root) && every(values.given.get(&root), values, depth),
        [Link::Call(_)] => every(values.returned.get(&root), values, depth),
        [Link::Member(method, _), Link::Call(_)] if root == "this" || values.types.contains(&root) => every(values.returned.get(method), values, depth),
        _ => false,
    }
}

fn every(given: Option<&Vec<&SyntaxNode>>, values: &Values, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else { return false };
    given.is_some_and(|given| !given.is_empty() && given.iter().all(|value| written(value, values, depth)))
}
