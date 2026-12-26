//! The types of the parameters and locals of one Swift body, from their annotations or from the
//! type they are created as, as `SwiftLocalTypes` reads them.

use super::syntax::{OTHER_BODIES, child, find, is_type_name, plain_text, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The typed names of `parameters` and of the declarations of `body`.
pub fn local_types(parameters: Option<&SyntaxNode>, body: &SyntaxNode) -> HashMap<String, String> {
    let mut types = HashMap::new();
    if let Some(parameters) = parameters {
        parameter_types(parameters, &mut types);
    }
    declarations(body, &mut types);
    types
}

fn parameter_types(node: &SyntaxNode, types: &mut HashMap<String, String>) {
    if node.kind == "parameter" {
        if let (Some(name), Some(annotation)) = (child(node, "local_parameter_name"), child(node, "type_annotation"))
            && let Some(found) = declared(annotation)
        {
            types.insert(text(name), found);
        }
        return;
    }
    for c in &node.children {
        parameter_types(c, types);
    }
}

fn declarations(node: &SyntaxNode, types: &mut HashMap<String, String>) {
    if OTHER_BODIES.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == "pattern_initializer" {
        declaration(node, types);
    }
    for c in &node.children {
        declarations(c, types);
    }
}

fn declaration(node: &SyntaxNode, types: &mut HashMap<String, String>) {
    let Some(pattern) = child(node, "pattern") else { return };
    let Some(identifier) = child(pattern, "identifier_pattern") else { return };
    let found = match (child(pattern, "type_annotation"), child(node, "initializer")) {
        (Some(annotation), _) => declared(annotation),
        (None, Some(initializer)) => created(initializer),
        (None, None) => None,
    };
    if let Some(found) = found {
        types.insert(text(identifier), found);
    }
}

fn declared(annotation: &SyntaxNode) -> Option<String> {
    let name = text(find(find(annotation, "type_identifier")?, "type_name")?);
    is_type_name(&name).then_some(name)
}

fn created(initializer: &SyntaxNode) -> Option<String> {
    let expression = child(initializer, "expression")?;
    if child(expression, "binary_expressions").is_some() {
        return None;
    }
    let call = child(child(expression, "prefix_expression")?, "postfix_expression")?;
    match call.children.as_slice() {
        [callee, clause] if clause.kind == "function_call_argument_clause" => {
            let name = plain_text(callee);
            is_type_name(&name).then_some(name)
        }
        _ => None,
    }
}
