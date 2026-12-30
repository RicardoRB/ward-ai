//! `a % b == 0` where the source does not show an unsigned integer: `is_multiple_of` exists only on those, and an
//! integer that nothing types is an `i32`.
use super::declared::{Typer, referred};
use super::{Place, at_places, place};
use crate::domain::trees::text;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;

pub fn is_multiple_of(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let mut typer = Typer::of(root);
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let Some((left, right)) = remainder(node).filter(|_| node.kind == "expression") else { return };
        if ![left, right].into_iter().any(|one| typer.type_of(one, above).is_some_and(|ty| unsigned(referred(&ty)))) {
            excused.insert(place(node));
        }
    });
    excused
}

/// The two operands of the `%` that the comparison compares.
fn remainder(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    let mut left = node.children.first()?;
    if let [open, inner, close] = left.children.as_slice()
        && text(open) == "("
        && text(close) == ")"
    {
        left = inner;
    }
    let [dividend, operator, divisor] = left.children.as_slice() else { return None };
    (text(operator) == "%").then_some((dividend, divisor))
}

fn unsigned(ty: &str) -> bool {
    let ty = ty.strip_prefix("Wrapping<").and_then(|one| one.strip_suffix('>')).unwrap_or(ty);
    matches!(ty, "u8" | "u16" | "u32" | "u64" | "u128" | "usize")
}
