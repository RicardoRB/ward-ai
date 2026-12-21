//! The arms of one `match` that spell the same body.
use super::arm_types::{BindingTypes, Variants, binding_types};
use super::{Found, ranges};
use crate::domain::trees::{child, find, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// One arm: its pattern, whether a guard follows it, its body and where it starts, and the types of what it binds
/// when the file declares them all.
struct Arm {
    pattern: String,
    guarded: bool,
    body: String,
    span: Span,
    types: Option<BindingTypes>,
}

/// Every arm without a guard whose body is the body of an earlier arm without a guard; the arm that would stay is not reported.
pub(super) fn match_same_arms(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &Variants::of(root), &mut found);
    found
}

fn visit(node: &SyntaxNode, variants: &Variants, found: &mut Vec<Found>) {
    if node.kind == "matchArms" {
        scan(&arms(node, variants), found);
    }
    node.children.iter().for_each(|child| visit(child, variants, found));
}

fn arms(node: &SyntaxNode, variants: &Variants) -> Vec<Arm> {
    let mut arms = Vec::new();
    for (index, arm) in node.children.iter().enumerate().filter(|(_, c)| c.kind == "matchArm") {
        let arrow = node.children.get(index + 1).is_some_and(|c| c.kind == "'=>'");
        let Some(body) = node.children.get(index + 2).filter(|_| arrow) else { continue };
        arms.push(Arm {
            pattern: arm.children.first().map(text).unwrap_or_default(),
            guarded: arm.children.iter().any(|c| c.kind == "matchArmGuard"),
            body: text(body).trim_end_matches(',').to_owned(),
            span: arm.span,
            types: child(arm, "pattern").and_then(|pattern| binding_types(pattern, variants)),
        });
    }
    arms
}

fn scan(arms: &[Arm], found: &mut Vec<Found>) {
    for (index, arm) in arms.iter().enumerate() {
        let Some(at) = arms[..index].iter().position(|e| same(e, arm)) else { continue };
        let earlier = &arms[at];
        // A pattern `a | b` needs each name to have one type, so arms whose names may have two types cannot merge.
        if !same_binding_types(earlier, arm) {
            continue;
        }
        let blocked = arms[at + 1..index].iter().any(|between| between.body != arm.body && may_overlap(&between.pattern, &arm.pattern));
        found.push(if blocked { Found::unsure(arm.span) } else { Found::sure(arm.span) });
    }
}

/// The path or literal a pattern starts with, up to its first bracket, bar or space.
fn head(pattern: &str) -> &str {
    pattern.split(['(', '{', '[', '|', ' ']).next().unwrap_or_default()
}

/// Whether `pattern` names `head` as one of its alternatives or parts.
fn mentions(pattern: &str, head: &str) -> bool {
    pattern.split(['|', ' ', '(', ')', '{', '}', ',', '&', '@']).any(|word| word == head)
}

/// Whether two patterns may match one value: a pattern that starts with a bracket or a name is a catch-all of its
/// kind, and two constructors overlap when one names the other. A later arm that overlaps an arm between it and the
/// arm it equals cannot join the earlier one without changing which arm a value reaches.
fn may_overlap(first: &str, second: &str) -> bool {
    let (left, right) = (head(first), head(second));
    let open = |h: &str| h.is_empty() || h.starts_with(|c: char| c.is_lowercase() || c == '_');
    open(left) || open(right) || mentions(first, right) || mentions(second, left)
}

fn same(earlier: &Arm, arm: &Arm) -> bool {
    // An arm under an attribute such as `#[cfg(..)]` exists only in some builds, so it cannot join another arm.
    let attributed = |a: &Arm| a.pattern.starts_with('#');
    !earlier.guarded
        && !arm.guarded
        && !attributed(earlier)
        && !attributed(arm)
        && earlier.pattern != "_"
        && arm.pattern != "_"
        && earlier.body == arm.body
}

/// Whether the names that the two arms bind have the same types: the arms bind nothing, or the file declares the type
/// of every name and the types agree.
fn same_binding_types(earlier: &Arm, arm: &Arm) -> bool {
    match (&earlier.types, &arm.types) {
        (Some(first), Some(second)) => first == second,
        _ => false,
    }
}

/// One arm whose pattern is an integer literal or a closed range of literals, as the values it covers.
struct Covered {
    low: u128,
    high: u128,
    span: Span,
}

/// Every arm without a guard that covers a value which an earlier arm of literals or ranges already covers.
pub(super) fn match_overlapping_arm(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit_overlaps(root, &mut found);
    found
}

fn visit_overlaps(node: &SyntaxNode, found: &mut Vec<Found>) {
    if node.kind == "matchArms" {
        let covered: Vec<Covered> = node.children.iter().filter(|c| c.kind == "matchArm").filter_map(covered).collect();
        for (index, arm) in covered.iter().enumerate() {
            if covered[..index].iter().any(|earlier| earlier.low <= arm.high && arm.low <= earlier.high) {
                found.push(Found::sure(arm.span));
            }
        }
    }
    node.children.iter().for_each(|child| visit_overlaps(child, found));
}

fn covered(arm: &SyntaxNode) -> Option<Covered> {
    if arm.children.iter().any(|c| c.kind == "matchArmGuard") {
        return None;
    }
    let pattern = find(arm, "pattern")?;
    if let Some(range) = find(pattern, "rangePattern").filter(|r| text(r) == text(pattern)) {
        return range_of(range, arm.span);
    }
    let literal = find(pattern, "literalPattern").filter(|l| text(l) == text(pattern))?;
    let value = ranges::integer(&text(literal))?;
    Some(Covered { low: value, high: value, span: arm.span })
}

fn range_of(range: &SyntaxNode, span: Span) -> Option<Covered> {
    let [start, operator, end] = range.children.as_slice() else { return None };
    let (low, high) = (ranges::integer(&text(start))?, ranges::integer(&text(end))?);
    let high = if operator.kind == "'..='" { high } else { high.checked_sub(1)? };
    (low <= high).then_some(Covered { low, high, span })
}
