//! Two comparisons of one operand with integer literals in a chain of `&&` or `||`, of which one decides the other.
use super::operands::{binary, symbol};
use super::{Found, ranges};
use crate::domain::trees::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// One side of a bound: the compared text, whether the value is bounded from below, the operator and the literal.
struct Bound {
    operand: String,
    lower: bool,
    operator: String,
    value: u128,
    span: Span,
}

/// Every chain that has a later comparison implied by, or implying, an earlier one on the same operand.
pub(super) fn redundant_comparisons(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, None, &mut found);
    found
}

fn visit(node: &SyntaxNode, parent: Option<&str>, found: &mut Vec<Found>) {
    let own = binary(node).map(|(_, operator, _)| symbol(operator)).filter(|s| s == "&&" || s == "||");
    if own.is_some() && own.as_deref() != parent {
        chain(node, found);
    }
    node.children.iter().for_each(|child| visit(child, own.as_deref(), found));
}

fn chain(node: &SyntaxNode, found: &mut Vec<Found>) {
    let mut operands = Vec::new();
    flatten(node, &mut operands);
    let bounds: Vec<Bound> = operands.into_iter().filter_map(bound).collect();
    for (index, later) in bounds.iter().enumerate().skip(1) {
        if bounds[..index].iter().any(|earlier| overlaps(earlier, later)) {
            let sure = !later.operand.contains('(');
            found.push(if sure { Found::sure(later.span) } else { Found::unsure(later.span) });
        }
    }
}

/// The operands of a chain of one operator, left to right.
fn flatten<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    let Some((left, operator, right)) = binary(node) else { return };
    let same = |side: &SyntaxNode| binary(side).is_some_and(|(_, o, _)| symbol(o) == symbol(operator));
    for side in [left, right] {
        if same(side) {
            flatten(side, out);
        } else {
            out.push(side);
        }
    }
}

fn bound(node: &SyntaxNode) -> Option<Bound> {
    let (left, operator, right) = binary(node).filter(|(_, o, _)| o.kind == "comparisonOperator")?;
    let operator = symbol(operator);
    let lower = match operator.as_str() {
        ">" | ">=" => true,
        "<" | "<=" => false,
        _ => return None,
    };
    let value = ranges::literal(right)?;
    Some(Bound { operand: text(left), lower, operator, value, span: node.span })
}

/// Whether both bounds hold the same side of the same operand, and are not the very same comparison.
fn overlaps(earlier: &Bound, later: &Bound) -> bool {
    earlier.operand == later.operand
        && earlier.lower == later.lower
        && (earlier.value != later.value || earlier.operator != later.operator)
}
