//! Checks of where the opening brace of a declaration sits.
use super::trees::{end_line, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const DECLARATIONS: [&str; 7] = [
    "function_declaration",
    "initializer_declaration",
    "class_declaration",
    "struct_declaration",
    "enum_declaration",
    "protocol_declaration",
    "extension_declaration",
];

/// `swift-contrasted-opening-brace`: the opening brace of a function or of a type on the line of the
/// token before it, not on a line of its own.
#[must_use]
pub fn contrasted_opening_brace(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    if DECLARATIONS.contains(&node.kind.as_str()) {
        found.extend(brace_after_token_line(node));
    }
    node.children.iter().for_each(|part| visit(part, found));
}

fn brace_after_token_line(declaration: &SyntaxNode) -> Option<Span> {
    let tokens = leaves(declaration);
    let at = tokens.iter().position(|leaf| token(leaf) == Some("{"))?;
    let brace = tokens[at];
    let before = tokens.get(at.checked_sub(1)?)?;
    (end_line(before) == brace.span.start_line()).then_some(brace.span)
}
