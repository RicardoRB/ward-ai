//! The `shift-of-sum` check: a shift whose right operand is an unparenthesized sum or difference.
//! It reads the operator tokens of the syntax tree, so the same characters inside a string or
//! character literal are never a shift.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";
const SHIFTS: [&str; 3] = ["<<", ">>", ">>>"];
const SUMS: [&str; 2] = ["+", "-"];
const BINARY_PARTS: usize = 3;

/// Whether `node` is a binary expression whose operator is one of `operators`.
fn operator_of(node: &SyntaxNode, operators: &[&str]) -> bool {
    let parts = &node.children;
    let (Some(left), Some(right)) = (parts.first(), parts.last()) else {
        return false;
    };
    if parts.len() < BINARY_PARTS || left.kind != EXPRESSION || right.kind != EXPRESSION {
        return false;
    }
    let joined: String = parts[1..parts.len() - 1].iter().map(text).collect();
    operators.contains(&joined.as_str())
}

/// A shift of a sum: `x << 8 + y`, reported with the text of the shift as its value.
pub fn shift_of_sum() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|node| {
                operator_of(node, &SHIFTS)
                    && node
                        .children
                        .last()
                        .is_some_and(|right| operator_of(right, &SUMS))
            })
            .map(|node| Hit::with(node.span, text(node)))
            .collect()
    })
}
