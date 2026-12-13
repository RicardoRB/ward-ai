//! `swift-variable-shadowing`: a local `let` or `var` that reuses the name of a local declared in an
//! enclosing block of the same function.
use super::trees::{child, descendants, token};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The name of each local constant or variable that hides an outer local. An optional binding
/// (`if let a = a`) and a parameter are not declarations of this kind.
#[must_use]
pub fn variable_shadowing(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut Vec::new(), &mut found);
    found
}

fn visit(node: &SyntaxNode, frames: &mut Vec<HashSet<String>>, found: &mut Vec<Span>) {
    match node.kind.as_str() {
        "function_declaration" | "initializer_declaration" | "class_declaration" | "struct_declaration" | "enum_declaration" | "actor_declaration" | "extension_declaration" | "protocol_declaration" => {
            let mut fresh = Vec::new();
            node.children.iter().for_each(|c| visit(c, &mut fresh, found));
        }
        "code_block" | "closure_expression" | "switch_case" => {
            frames.push(HashSet::new());
            node.children.iter().for_each(|c| visit(c, frames, found));
            frames.pop();
        }
        "variable_declaration" | "constant_declaration" => {
            // The name is in scope after its initializer, not inside it.
            node.children.iter().for_each(|c| visit(c, frames, found));
            declare(node, frames, found);
        }
        _ => node.children.iter().for_each(|c| visit(c, frames, found)),
    }
}

fn declare(node: &SyntaxNode, frames: &mut [HashSet<String>], found: &mut Vec<Span>) {
    let Some((current, outer)) = frames.split_last_mut() else { return };
    let Some(list) = child(node, "pattern_initializer_list") else { return };
    // Only the declared patterns: a closure in an initializer declares names in a frame of its own.
    for initializer in list.children.iter().filter(|c| c.kind == "pattern_initializer") {
        let Some(pattern) = child(initializer, "pattern") else { continue };
        for identifier in descendants(pattern, "identifier_pattern") {
            for name in descendants(identifier, "Identifier") {
                let Some(text) = token(name).filter(|text| *text != "_") else { continue };
                if outer.iter().any(|frame| frame.contains(text)) {
                    found.push(name.span);
                }
                current.insert(text.to_owned());
            }
        }
    }
}
