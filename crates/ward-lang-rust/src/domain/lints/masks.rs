//! Comparisons of a masked value with an integer literal, which the mask settles or leaves unchanged.
use super::operands::{binary, symbol, unparen};
use super::{Found, ranges};
use ward_analysis_api::domain::ir::SyntaxNode;

/// `(x & mask) op value` or `(x | mask) op value` with both integers written as literals.
struct Comparison {
    and: bool,
    mask: u128,
    operator: String,
    value: u128,
}

/// Every comparison that a mask makes true or false whatever the other operand holds.
pub(super) fn bad_bit_mask(root: &SyntaxNode) -> Vec<Found> {
    scan(root, &mut |c, node| {
        settled(c).then(|| if c.and || matches!(c.operator.as_str(), "==" | "!=") { Found::sure(node.span) } else { Found::unsure(node.span) })
    })
}

/// Every `x | mask` compared with a bound that the mask never moves.
pub(super) fn ineffective_bit_mask(root: &SyntaxNode) -> Vec<Found> {
    scan(root, &mut |c, node| unchanged(c).then(|| Found::sure(node.span)))
}

fn scan(root: &SyntaxNode, test: &mut impl FnMut(&Comparison, &SyntaxNode) -> Option<Found>) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, test, &mut found);
    found
}

fn visit(node: &SyntaxNode, test: &mut impl FnMut(&Comparison, &SyntaxNode) -> Option<Found>, found: &mut Vec<Found>) {
    if let Some(found_here) = comparison(node).and_then(|c| test(&c, node)) {
        found.push(found_here);
    }
    node.children.iter().for_each(|child| visit(child, test, found));
}

fn comparison(node: &SyntaxNode) -> Option<Comparison> {
    let (left, operator, right) = binary(node)?;
    if operator.kind != "comparisonOperator" {
        return None;
    }
    let value = ranges::literal(right)?;
    let (a, mask_operator, b) = binary(unparen(left))?;
    let and = match symbol(mask_operator).as_str() {
        "&" => true,
        "|" => false,
        _ => return None,
    };
    let mask = match (ranges::literal(a), ranges::literal(b)) {
        (Some(mask), None) | (None, Some(mask)) => mask,
        _ => return None,
    };
    Some(Comparison { and, mask, operator: symbol(operator), value })
}

/// Whether the comparison has one outcome for every value of the other operand: a masked value stays within the bits of
/// the mask, and an or-ed value keeps them.
fn settled(c: &Comparison) -> bool {
    let (mask, value) = (c.mask, c.value);
    match (c.and, c.operator.as_str()) {
        (true, "==" | "!=") => value & !mask != 0,
        (true, "<" | ">=") => mask < value,
        (true, "<=" | ">") => mask <= value,
        (false, "==" | "!=") => mask & !value != 0,
        (false, "<=" | ">") => mask > value,
        (false, "<" | ">=") => mask >= value,
        _ => false,
    }
}

/// Whether the or-ed bits lie below the bound, so they cannot change which side of it the value falls on.
fn unchanged(c: &Comparison) -> bool {
    let below = |bound: u128| bound.is_power_of_two() && c.mask != 0 && c.mask < bound;
    match (c.and, c.operator.as_str()) {
        (false, "<" | ">=") => below(c.value),
        (false, "<=" | ">") => c.value.checked_add(1).is_some_and(|bound| c.mask <= c.value && below(bound)),
        _ => false,
    }
}
