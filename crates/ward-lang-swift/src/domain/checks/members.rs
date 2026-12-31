//! Checks of switch cases, class members, sendable types and return clauses.
use super::trees::{after, child, compact, descendants, has_token, leaves};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// `swift-switch-case-on-newline`: a case whose body starts on the line of its label.
#[must_use]
pub fn switch_case_on_newline(root: &SyntaxNode) -> Vec<Span> {
    descendants(root, "switch_case")
        .into_iter()
        .filter(|node| {
            let mut label = Vec::new();
            let mut body = Vec::new();
            for child in &node.children {
                if child.kind.ends_with("_label") {
                    label.extend(leaves(child));
                } else if child.kind == "statements" {
                    body.extend(leaves(child));
                }
            }
            match (label.last(), body.first()) {
                (Some(last), Some(first)) => last.span.end_line() == first.span.start_line(),
                _ => false,
            }
        })
        .map(|node| node.span)
        .collect()
}

/// `swift-static-over-final-class`: a `class` member that is final itself or sits in a final class.
#[must_use]
pub fn static_over_final_class(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    final_class_members(root, None, &mut found);
    found
}

fn final_class_members(node: &SyntaxNode, class: Option<&SyntaxNode>, found: &mut Vec<Span>) {
    let member = matches!(
        node.kind.as_str(),
        "function_declaration" | "variable_declaration" | "subscript_declaration"
    );
    if member
        && heads_have(node, "class")
        && (heads_have(node, "final") || class.is_some_and(is_final))
    {
        found.push(node.span);
    }
    let scope = if node.kind == "class_declaration" {
        Some(node)
    } else {
        class
    };
    node.children
        .iter()
        .for_each(|child| final_class_members(child, scope, found));
}

fn heads_have(member: &SyntaxNode, text: &str) -> bool {
    member
        .children
        .iter()
        .filter(|child| child.kind.ends_with("head"))
        .any(|head| has_token(head, text))
}

fn is_final(class: &SyntaxNode) -> bool {
    class
        .children
        .iter()
        .filter(|child| !child.kind.ends_with("body"))
        .any(|child| has_token(child, "final"))
}

/// `swift-redundant-sendable`: an actor or `@MainActor` type that also conforms to `Sendable`.
#[must_use]
pub fn redundant_sendable(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for kind in [
        "class_declaration",
        "struct_declaration",
        "enum_declaration",
        "actor_declaration",
    ] {
        for node in descendants(root, kind) {
            let sendable =
                child(node, "type_inheritance_clause").is_some_and(|c| has_token(c, "Sendable"));
            let actor = node.kind == "actor_declaration"
                || node
                    .children
                    .iter()
                    .filter(|child| !child.kind.ends_with("body"))
                    .any(|child| has_token(child, "actor"));
            let main_actor =
                child(node, "attributes").is_some_and(|a| compact(a).contains("MainActor"));
            if sendable
                && (actor || main_actor)
                && let Some(name) = node.children.iter().find(|c| c.kind.ends_with("_name"))
            {
                found.push(name.span);
            }
        }
    }
    found
}

/// `swift-redundant-void-return`: a `-> Void` or `-> ()` of a function or closure signature,
/// reported right after the token before it.
#[must_use]
pub fn redundant_void_return(root: &SyntaxNode) -> Vec<Span> {
    let all = leaves(root);
    let index: BTreeMap<usize, usize> = all
        .iter()
        .enumerate()
        .map(|(i, leaf)| (leaf.span.start_offset(), i))
        .collect();
    let mut found = Vec::new();
    void_results(root, "", &all, &index, &mut found);
    found
}

fn void_results(
    node: &SyntaxNode,
    parent: &str,
    all: &[&SyntaxNode],
    index: &BTreeMap<usize, usize>,
    found: &mut Vec<Span>,
) {
    let signature = matches!(parent, "function_signature" | "closure_signature");
    let void = child(node, "type_").is_some_and(|t| matches!(compact(t).as_str(), "Void" | "()"));
    if node.kind == "function_result"
        && signature
        && void
        && let Some(first) = leaves(node).first()
        && let Some(&at) = index.get(&first.span.start_offset())
        && at > 0
    {
        found.push(after(all[at - 1]));
    }
    node.children
        .iter()
        .for_each(|child| void_results(child, &node.kind, all, index, found));
}

/// `swift-redundant-modifier`: `internal` where it is the access the declaration has without it.
/// A member of a `public`, `package` or private extension has the extension's access instead.
#[must_use]
pub fn redundant_internal(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    internal_modifiers(root, false, &mut found);
    found
}

fn internal_modifiers(node: &SyntaxNode, needed: bool, found: &mut Vec<Span>) {
    let needed = match node.kind.as_str() {
        "extension_declaration" => node.children.iter().any(|part| part.kind == "access_level_modifier" && !is_internal(part)),
        "class_body" | "struct_body" | "union_style_enum" | "raw_value_style_enum" | "actor_body" => false,
        "import_declaration" => return,
        _ => needed,
    };
    if node.kind == "access_level_modifier" && !needed && is_internal(node) {
        found.push(node.span);
    }
    node.children.iter().for_each(|part| internal_modifiers(part, needed, found));
}

/// Whether the modifier is `internal`, and not `internal(set)`.
fn is_internal(modifier: &SyntaxNode) -> bool {
    modifier.children.len() == 1 && has_token(modifier, "internal")
}
