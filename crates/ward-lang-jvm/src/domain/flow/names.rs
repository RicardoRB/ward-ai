//! Names in Java syntax: the identifier of a declaration, simple variables and assignments.

use super::syntax::{first_of, parts, text, unwrap};
use ward_analysis_api::domain::ir::SyntaxNode;

const COMPOUND: [&str; 11] = [
    "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>=",
];

/// The identifier a holder declares.
pub(super) fn identifier_of(holder: Option<&SyntaxNode>) -> Option<&SyntaxNode> {
    first_of(&parts(holder?), "identifier")
}

/// The name a resource declares.
pub(super) fn name_of_resource<'a>(resource_parts: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    first_of(resource_parts, "identifier")
        .or_else(|| identifier_of(first_of(resource_parts, "variableDeclaratorId")))
}

/// Whether `operator` is `=` or a compound assignment.
pub(super) fn is_assignment(operator: &SyntaxNode) -> bool {
    let written = text(operator);
    written == "=" || COMPOUND.contains(&written.as_str())
}

/// Whether `part` is `++` or `--`.
pub(super) fn is_operator(part: &SyntaxNode) -> bool {
    let written = text(part);
    written == "++" || written == "--"
}

/// The identifier of a node that is only a variable name.
pub(super) fn simple_variable(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let value = unwrap(node);
    if value.kind != "primary" {
        return None;
    }
    let inner = parts(value);
    (inner.len() == 1 && inner[0].kind == "identifier").then(|| inner[0])
}

/// The variable names read below `node`.
pub(super) fn names_in(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    if let Some(name) = simple_variable(node) {
        return vec![name];
    }
    node.children.iter().flat_map(names_in).collect()
}
