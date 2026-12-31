//! `swift-static-operator`: an operator declared outside a type, unless no type could hold it. A
//! member operator needs an operand of its type, so an operator that only takes tuples, functions
//! and its own unconstrained generic parameters has nowhere else to stand.
use super::trees::{child, children, compact, descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The bodies whose operators are members already.
const BODIES: [&str; 6] =
    ["class_body", "struct_body", "extension_body", "protocol_body", "union_style_enum", "raw_value_style_enum"];

/// The operator functions of the file that could be members of a type, in document order.
#[must_use]
pub fn static_operator(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    collect(root, &mut found);
    found
}

fn collect(node: &SyntaxNode, found: &mut Vec<Span>) {
    if BODIES.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == "function_declaration" && is_operator(node) && !homeless(node) {
        found.push(node.span);
    }
    node.children.iter().for_each(|child| collect(child, found));
}

fn is_operator(function: &SyntaxNode) -> bool {
    child(function, "function_name").is_some_and(|name| {
        compact(name).starts_with(|first: char| !(first.is_alphanumeric() || first == '_' || first == '`'))
    })
}

/// Whether every parameter has a type that no extension can name.
fn homeless(function: &SyntaxNode) -> bool {
    let parameters: Vec<&SyntaxNode> = child(function, "function_signature")
        .and_then(|signature| child(signature, "parameter_clause"))
        .map(|clause| descendants(clause, "parameter"))
        .unwrap_or_default();
    let generics = unconstrained_generics(function);
    !parameters.is_empty()
        && parameters.iter().all(|parameter| {
            child(parameter, "type_annotation")
                .and_then(|annotation| child(annotation, "type_"))
                .is_some_and(|written| {
                    child(written, "function_type").is_some()
                        || child(written, "tuple_type").is_some_and(|tuple| compact(tuple).contains(','))
                        || generics.contains(&compact(written))
                })
        })
}

/// The generic parameters of the function with no constraint, in its clause or in its `where`.
fn unconstrained_generics(function: &SyntaxNode) -> BTreeSet<String> {
    let Some(clause) = child(function, "generic_parameter_clause") else {
        return BTreeSet::new();
    };
    let constrained: BTreeSet<String> = child(function, "generic_where_clause")
        .map(|clause| {
            descendants(clause, "requirement")
                .into_iter()
                .filter_map(|requirement| requirement.children.first())
                .filter_map(|requirement| child(requirement, "type_identifier"))
                .map(compact)
                .collect()
        })
        .unwrap_or_default();
    descendants(clause, "generic_parameter_list")
        .into_iter()
        .flat_map(|list| children(list, "generic_parameter"))
        .filter(|parameter| parameter.children.len() == 1)
        .map(compact)
        .filter(|name| !constrained.contains(name))
        .collect()
}
