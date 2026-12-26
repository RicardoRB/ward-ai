//! tree-sitter lets the constant of `x is null || y` take `null || y`; the grammar's constant is
//! a `shift_expression`, so the operators below it apply to the whole `is` test. The test is
//! regrouped in `rotate`; this marks the constants that lose their tail.

use super::builder::{B, ch, field, is_value};
use super::primary::{is_chain, unroll};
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
    field(n, "pattern").and_then(last_constant).filter(|c| low_operators(*c).is_some())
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

/// The binary expression of a low operator that `n` is, or that an access chain took as its
/// receiver, as in `null || w?.Done`.
fn low_operators(n: Node) -> Option<Node> {
    let base = if is_chain(n.kind()) { unroll(n, &mut Vec::new()) } else { n };
    let low = base.kind() == "binary_expression"
        && field(base, "operator").is_some_and(|op| LOW.contains(&op.kind()));
    low.then_some(base)
}

/// The leftmost operand of `n` above the low operators.
pub(super) fn leftmost(n: Node) -> Node {
    low_operators(n).and_then(|low| ch(low).first().copied()).map_or(n, leftmost)
}
