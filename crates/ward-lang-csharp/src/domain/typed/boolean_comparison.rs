//! `redundant-boolean-comparison`: `flag == true`, `flag != false` and their mirrored forms on an
//! operand that is a plain `bool`. A `bool?` needs the comparison, because it turns `null` into a
//! `bool`, so an operand that is nullable, null-conditional or of an unknown type is left alone.

use super::library::{core, is_type, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("redundant-boolean-comparison", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["operator_expression", "primary_expression", "simple_name", "parenthesized_expression", "argument_value"];
const BOOLEAN: &str = "System.Boolean";

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    found.extend(redundant(node, types));
    node.children.iter().for_each(|c| visit(c, types, found));
}

/// The span of a comparison of a `bool` with a boolean literal.
fn redundant(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<Span> {
    let [left, op, right] = node.children.as_slice() else { return None };
    if node.kind != "operator_expression" || !matches!(text(op).as_str(), "==" | "!=") {
        return None;
    }
    let operand = match (is_boolean_literal(left), is_boolean_literal(right)) {
        (false, true) => left,
        (true, false) => right,
        _ => return None,
    };
    (!null_conditional(operand) && is_type(type_of(types, operand), BOOLEAN)).then_some(node.span)
}

fn is_boolean_literal(node: &SyntaxNode) -> bool {
    matches!(text(core(node)).as_str(), "true" | "false")
}

/// Whether the expression reads through `?.` or `?[`, which makes it a nullable value.
fn null_conditional(node: &SyntaxNode) -> bool {
    node.children.iter().any(|c| c.children.is_empty() && text(c) == "?") || node.children.first().is_some_and(null_conditional)
}
