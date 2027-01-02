//! The methods of one file that are given the application object, whose bodies the check reads in
//! their own file.

use super::chain::type_name;
use super::summary::Summary;
use super::tables::APP_TYPES;
use crate::domain::syntax::{descendants_of, has_token, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Adds to `found` the extension methods of an application object, and the methods and
/// constructors that take one.
pub fn collect(node: &SyntaxNode, found: &mut Summary) {
    match node.kind.as_str() {
        "method_declaration" | "local_function_declaration" => method(node, found),
        "constructor_declaration" => constructor(node, found),
        _ => {}
    }
    node.children.iter().for_each(|part| collect(part, found));
}

fn takes_application(parameter: &SyntaxNode) -> bool {
    parameter.child("type_").and_then(type_name).is_some_and(|t| APP_TYPES.contains(&t.as_str()))
}

fn method(node: &SyntaxNode, found: &mut Summary) {
    let written = node.child("member_name").unwrap_or(node);
    let Some(name) = written.child("identifier").map(text) else { return };
    let parameters: Vec<&SyntaxNode> = node.child("parameter_list").map(|l| l.children_of("parameter").collect()).unwrap_or_default();
    if parameters.iter().any(|p| takes_application(p)) {
        found.takers.insert(name.clone());
    }
    let extends = |p: &&SyntaxNode| takes_application(p) && p.child("parameter_modifier").is_some_and(|m| has_token(m, "this"));
    if parameters.first().is_some_and(extends) {
        found.extensions.insert(name);
    }
}

fn constructor(node: &SyntaxNode, found: &mut Summary) {
    if descendants_of(node, "parameter").into_iter().any(takes_application) {
        found.takers.extend(node.child("identifier").map(text));
    }
}
