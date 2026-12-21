//! Ranges written with two integer literals.
use super::Found;
use crate::domain::trees::{children, find, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The radix of hexadecimal and of octal literals.
const HEX_RADIX: u32 = 16;
const OCTAL_RADIX: u32 = 8;

/// Every `a..b` or `a..=b` whose literal start is greater than its literal end.
pub(super) fn reversed_empty(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    if node.kind == "expression" && is_reversed(node) {
        found.push(Found::sure(node.span));
    }
    node.children.iter().for_each(|child| visit(child, found));
}

fn is_reversed(node: &SyntaxNode) -> bool {
    let code: Vec<&SyntaxNode> = node.children.iter().filter(|c| c.kind != "comment").collect();
    let [start, operator, end] = code.as_slice() else { return false };
    if !matches!(operator.kind.as_str(), "'..'" | "'..='") {
        return false;
    }
    matches!((literal(start), literal(end)), (Some(a), Some(b)) if a > b)
}

/// The value of an unsuffixed or suffixed integer literal that `node` spells alone.
pub(super) fn literal(node: &SyntaxNode) -> Option<u128> {
    if node.kind != "expression" || node.children.len() != 1 {
        return None;
    }
    integer(&text(node))
}

pub(super) fn integer(source: &str) -> Option<u128> {
    let written = source.replace('_', "");
    let (radix, digits) = match written.get(..2) {
        Some("0x") => (HEX_RADIX, &written[2..]),
        Some("0b") => (2, &written[2..]),
        Some("0o") => (OCTAL_RADIX, &written[2..]),
        _ => (10, written.as_str()),
    };
    let end = digits
        .find(|c: char| !c.is_digit(radix))
        .unwrap_or(digits.len());
    let (number, suffix) = digits.split_at(end);
    let known = suffix.is_empty() || matches!(suffix.chars().next(), Some('u' | 'i'));
    if number.is_empty() || !known {
        return None;
    }
    u128::from_str_radix(number, radix).ok()
}

/// Every `pattern` of three or more integer literals that together cover one run of consecutive values.
pub(super) fn manual_range_patterns(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit_patterns(root, &mut found);
    found
}

fn visit_patterns(node: &SyntaxNode, found: &mut Vec<Found>) {
    if node.kind == "pattern" && is_run(node) {
        found.push(Found::sure(node.span));
    }
    node.children.iter().for_each(|child| visit_patterns(child, found));
}

/// Whether every alternative of the pattern is an integer literal and the values are consecutive.
fn is_run(pattern: &SyntaxNode) -> bool {
    let alternatives: Vec<&SyntaxNode> = children(pattern, "patternNoTopAlt").collect();
    if alternatives.len() < MOST_LITERALS {
        return false;
    }
    let values: Option<Vec<u128>> = alternatives
        .iter()
        .map(|alternative| {
            let literal = find(alternative, "literalPattern")?;
            (text(alternative) == text(literal) && literal.children.len() == 1).then_some(())?;
            integer(&text(literal))
        })
        .collect();
    let Some(mut values) = values else { return false };
    values.sort_unstable();
    values.windows(2).all(|pair| pair[1] == pair[0] + 1)
}

/// The fewest literals that a range pattern is clearer than.
const MOST_LITERALS: usize = 3;
