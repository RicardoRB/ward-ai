//! The members of a written union type, read from the tree.
use ward_analysis_api::domain::ir::SyntaxNode;

const UNION: &str = "unionOrIntersectionOrPrimaryType";

fn token(node: &SyntaxNode, wanted: &str) -> bool {
    node.children.is_empty() && crate::domain::syntax::text(node) == wanted
}

/// The types that `node`, a `type_` or a part of one, is a union of: parentheses are looked through,
/// and a type that is no union is its own only member.
pub fn union_members(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    match node.children.as_slice() {
        [only] => union_members(only),
        [open, inner, close] if token(open, "(") && token(close, ")") => union_members(inner),
        parts if node.kind == UNION && parts.iter().any(|part| token(part, "|")) => parts
            .iter()
            .filter(|part| !token(part, "|"))
            .flat_map(union_members)
            .collect(),
        _ => vec![node],
    }
}
