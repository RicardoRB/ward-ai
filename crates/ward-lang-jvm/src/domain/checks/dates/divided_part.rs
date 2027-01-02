//! A part of a value that is divided or reduced by a modulus: `value.getNano() % 1_000_000` wants
//! only what lies below the next unit, so the other part of the value plays no role.
use ward_analysis_api::domain::ir::SyntaxNode;

const EXPRESSION: &str = "expression";
const DIVIDING: [&str; 2] = ["'/'", "'%'"];

/// Whether `node`, with these ancestors and through parentheses and casts, is the left operand
/// of a `/` or a `%`.
#[must_use]
pub fn is_divided(node: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let mut current = node;
    for &parent in ancestors.iter().rev() {
        if let Some([left, operator, _]) = binary(parent) {
            return DIVIDING.contains(&operator.kind.as_str()) && left.span == current.span;
        }
        if !keeps_value(parent, current) {
            return false;
        }
        current = parent;
    }
    false
}

fn binary(node: &SyntaxNode) -> Option<&[SyntaxNode; 3]> {
    let parts: &[SyntaxNode; 3] = node.children.as_slice().try_into().ok()?;
    (node.kind == EXPRESSION && parts[0].kind == EXPRESSION && parts[2].kind == EXPRESSION)
        .then_some(parts)
}

/// Whether `parent` gives the value of `child`: parentheses, the wrapper of a primary or a cast.
fn keeps_value(parent: &SyntaxNode, child: &SyntaxNode) -> bool {
    match parent.kind.as_str() {
        "primary" => true,
        EXPRESSION => {
            let first = parent.children.first();
            parent.children.len() == 1
                || (first.is_some_and(|open| open.kind == "'('")
                    && parent.children.last().is_some_and(|last| last.span == child.span))
        }
        _ => false,
    }
}
