//! tree-sitter lets the constant of `x is null || y` take `null || y`; the grammar's constant is
//! a `shift_expression`, so the operators below it apply to the whole `is` test. The test is
//! regrouped in `rotate`; this marks the constants that lose their tail.

use super::builder::{B, ch, field, is_value};
use tree_sitter::Node;

/// The operators below `shift_expression` that a constant pattern cannot hold.
const LOW: &[&str] = &[
    "<", ">", "<=", ">=", "==", "!=", "&", "^", "|", "&&", "||", "??",
];

impl B<'_, '_> {
    /// The expression a constant pattern holds: the leftmost operand of a split constant.
    pub(super) fn constant_of<'t>(&self, n: Node<'t>) -> Node<'t> {
        if self.split.borrow().contains(&n.id()) {
            leftmost(n)
        } else {
            n
        }
    }
}

/// The constant of an `is` pattern test that holds operators it cannot.
pub(super) fn swallowing(n: Node) -> Option<Node> {
    if n.kind() != "is_pattern_expression" {
        return None;
    }
    field(n, "pattern").and_then(last_constant).filter(|c| is_low(*c))
}

/// The expression of the last constant pattern of a pattern.
fn last_constant(n: Node) -> Option<Node> {
    match n.kind() {
        "constant_pattern" => ch(n).into_iter().find(|c| is_value(*c)),
        "negated_pattern" | "and_pattern" | "or_pattern" => {
            ch(n).last().copied().and_then(last_constant)
        }
        _ => None,
    }
}

fn is_low(n: Node) -> bool {
    match n.kind() {
        "binary_expression" => field(n, "operator").is_some_and(|op| LOW.contains(&op.kind())),
        _ => false,
    }
}

/// The leftmost operand of `n` above the low operators.
pub(super) fn leftmost(n: Node) -> Node {
    if is_low(n) {
        ch(n).first().copied().map_or(n, leftmost)
    } else {
        n
    }
}
