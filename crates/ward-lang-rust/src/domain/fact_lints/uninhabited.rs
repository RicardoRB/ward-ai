//! The check on dereferences of types that have no value (#1278).
use super::shapes::every;
use super::FactCheck;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::RuleCheck;

/// The `*value` expressions whose type has no value: the never type or an enum with no variant.
fn dereferenced(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    every(root, "expression")
        .into_iter()
        .filter(|node| types.at(&node.span).annotations.iter().any(|note| note == "deref:uninhabited"))
        .map(|node| node.span)
        .collect()
}

/// A function whose return type is a reference to a type that has no value.
fn returns_reference(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    every(node, "referenceType").first().is_some_and(|written| types.at(&written.span).annotations.iter().any(|note| note == "return:uninhabited-reference"))
}

/// A reference to a type that has no value: a function that returns one, and a `*value` that reads one.
#[must_use]
pub fn uninhabited_references(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["referenceType", "expression", "pathExpression", "literalExpression"], |root, types| {
        let returned = every(root, "functionReturnType").into_iter().filter(|node| returns_reference(node, types)).map(|node| node.span);
        returned.chain(dereferenced(root, types)).collect()
    })
}
