//! Checks of a type that names itself where `Self` would do.
use super::trees::{child, compact, descendants, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const TYPES: [&str; 4] = ["class_declaration", "struct_declaration", "enum_declaration", "protocol_declaration"];

/// `swift-prefer-self-in-static-references`: the name of a struct, an enum or a final class used as a
/// value inside its own body, outside a nested type and outside the default value of an instance
/// property. A generic type is left out, because its name may stand for other arguments than its own.
#[must_use]
pub fn prefer_self_in_static_references(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for kind in ["struct_declaration", "enum_declaration", "class_declaration"] {
        for declaration in descendants(root, kind) {
            if let Some(name) = plain_name(declaration) {
                visit(declaration, &name, false, &mut found);
            }
        }
    }
    found.sort_by_key(Span::start_offset);
    found
}

fn plain_name(declaration: &SyntaxNode) -> Option<String> {
    let head = ["union_style_enum", "raw_value_style_enum"].into_iter().find_map(|kind| child(declaration, kind)).unwrap_or(declaration);
    if child(head, "generic_parameter_clause").is_some() || !can_be_self(declaration) {
        return None;
    }
    let name = ["struct_name", "enum_name", "class_name"].into_iter().find_map(|kind| child(head, kind))?;
    Some(compact(name))
}

fn can_be_self(declaration: &SyntaxNode) -> bool {
    if declaration.kind != "class_declaration" {
        return true;
    }
    let tokens: Vec<&str> = leaves(declaration).into_iter().filter_map(token).collect();
    let Some(keyword) = tokens.iter().position(|text| *text == "class") else {
        return false;
    };
    tokens[..keyword].contains(&"final")
}

fn visit(node: &SyntaxNode, name: &str, skip_initializer: bool, found: &mut Vec<Span>) {
    for part in &node.children {
        if TYPES.contains(&part.kind.as_str()) {
            continue;
        }
        match part.kind.as_str() {
            "variable_declaration" | "constant_declaration" => visit(part, name, !is_static(part), found),
            "initializer" if skip_initializer => {}
            "primary_expression" if compact(part) == name && child(part, "declaration_identifier").is_some() => found.push(part.span),
            _ => visit(part, name, skip_initializer, found),
        }
    }
}

fn is_static(declaration: &SyntaxNode) -> bool {
    let head = child(declaration, "variable_declaration_head").unwrap_or(declaration);
    child(head, "declaration_modifiers")
        .is_some_and(|modifiers| leaves(modifiers).into_iter().filter_map(token).any(|text| matches!(text, "static" | "class")))
}
