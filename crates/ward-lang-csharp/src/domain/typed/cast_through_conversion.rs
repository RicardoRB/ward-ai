//! `hidden-explicit-cast-in-source`: a cast `(Derived)value` where `value` is of a type that
//! declares a user-defined explicit conversion to a base class of `Derived`. The compiler runs the
//! conversion and then casts the result down, and only one cast is in the source. Both types must
//! be classes or structs of the project whose bases the project declares; the facts decide it
//! (an unknown type, a second candidate conversion or an operator that cannot be read gives nothing).

use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("hidden-explicit-cast-in-source", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["cast_expression"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "cast_expression" && types.hidden_cast(&node.span) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}
