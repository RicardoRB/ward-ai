//! `unused-expression-value`: a call used as a statement whose method returns a value, which the
//! statement drops. The method must resolve and its return type must be known and not `void`.
//! Assigning to a discard (`_ = Call();`) says the value is dropped on purpose.

use super::library::{FACT_KINDS, core};
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("unused-expression-value", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "expression_statement"
        && let Some(call) = child(node, "statement_expression").map(core).filter(|c| c.kind == "primary_expression" && c.children.get(1).is_some_and(|open| text(open) == "("))
        && types.call_target(&call.span).and_then(|t| t.return_type.as_ref()).is_some_and(|r| !matches!(r.name.as_str(), "void" | "System.Void"))
    {
        found.push(call.span);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}
