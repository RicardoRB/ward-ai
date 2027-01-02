//! `implicitly-typed-lambda`: a lambda that writes the type of every parameter, as the initializer
//! of a local or field whose declared type is a delegate of `System` (`Func`, `Action`,
//! `Predicate`, `Comparison`, `Converter`, `EventHandler`). The delegate gives the parameter
//! types, so they can be left out. A lambda with a modifier on a parameter, an attribute, an
//! explicit return type or no parameter is left alone, as is a `var` declaration, whose natural
//! type comes from the written types.

use super::collection_expression::declared_initializers;
use super::library::{core, type_of};
use crate::domain::syntax::{child, children};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("implicitly-typed-lambda", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["type_", "primary_expression"];

const DELEGATES: [&str; 6] = ["System.Func", "System.Action", "System.Predicate", "System.Comparison", "System.Converter", "System.EventHandler"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if let Some((ty, initializers)) = declared_initializers(node) && type_of(types, ty).is_some_and(|t| t.array_depth == 0 && DELEGATES.contains(&t.name.as_str())) {
        found.extend(initializers.into_iter().filter_map(|i| i.children.first()).map(core).filter(|l| explicitly_typed(l)).map(|l| l.span));
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

/// Whether `lambda` is `(T a, U b) => ...` with a plain type and name for each parameter.
fn explicitly_typed(lambda: &SyntaxNode) -> bool {
    let plain = lambda.kind == "lambda_expression" && lambda.children.iter().all(|c| matches!(c.kind.as_str(), "lambda_modifier" | "anonymous_function_signature" | "anonymous_function_body") || c.children.is_empty());
    let Some(signature) = child(lambda, "anonymous_function_signature").and_then(|s| child(s, "explicit_anonymous_function_signature")) else { return false };
    let Some(list) = child(signature, "explicit_anonymous_function_parameter_list") else { return false };
    let parameters: Vec<&SyntaxNode> = children(list, "explicit_anonymous_function_parameter").collect();
    plain && !parameters.is_empty() && parameters.iter().all(|p| p.children.len() == 2 && child(p, "type_").is_some() && child(p, "identifier").is_some())
}
