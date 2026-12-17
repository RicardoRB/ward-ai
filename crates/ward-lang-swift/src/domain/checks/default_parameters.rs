//! `swift-discouraged-default-parameter`: a default parameter value on a function or initializer that
//! has the internal or package access level.
use super::access::access_modifiers;
use super::trees::{child, descendants, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const TYPES: &[&str] = &["class_declaration", "struct_declaration", "enum_declaration", "actor_declaration"];

/// The `=` of each default value of an internal or package function, outside function bodies.
#[must_use]
pub fn discouraged_default_parameter(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    let kind = node.kind.as_str();
    let hidden = |levels: &[&str]| access_modifiers(node).iter().any(|m| leaves(m).first().and_then(|l| token(l)).is_some_and(|t| levels.contains(&t)));
    if kind == "code_block" || kind == "closure_expression" || kind == "protocol_declaration" {
        return;
    }
    // An extension with an access level gives it to its members; a private type hides them.
    if (kind == "extension_declaration" && !access_modifiers(node).is_empty()) || (TYPES.contains(&kind) && hidden(&["private", "fileprivate"])) {
        return;
    }
    if (kind == "function_declaration" || kind == "initializer_declaration") && access_modifiers(node).iter().all(|m| leaves(m).first().and_then(|l| token(l)).is_some_and(|t| t == "internal" || t == "package")) {
        found.extend(defaults(node));
    }
    node.children.iter().for_each(|c| visit(c, found));
}

fn defaults(function: &SyntaxNode) -> Vec<Span> {
    let clause = child(function, "parameter_clause").or_else(|| child(function, "function_signature").and_then(|s| child(s, "parameter_clause")));
    clause
        .into_iter()
        .flat_map(|clause| descendants(clause, "default_argument_clause"))
        .filter_map(|default| child(default, "assignment_operator"))
        .map(|operator| operator.span)
        .collect()
}
