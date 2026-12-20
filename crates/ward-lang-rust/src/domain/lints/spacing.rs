//! Spacing that makes code read as something other than what it is.
use super::Found;
use super::operands::{binary, code, symbol};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The children of an `if` without `else`: `if`, the condition and the block.
const PLAIN_IF_PARTS: usize = 3;

/// Two `if` statements without an `else` that stand on one line, as `if a { } if b { }`.
pub(super) fn possible_missing_else(root: &SyntaxNode) -> Vec<Found> {
    walk(root, &mut |node, found| {
        if node.kind != "statements" {
            return;
        }
        for pair in code(node).windows(2) {
            let first = if_of(pair[0]).filter(|i| code(i).len() == PLAIN_IF_PARTS);
            if first.is_some() && if_of(pair[1]).is_some() && pair[0].span.end_line() == pair[1].span.start_line() {
                found.push(Found::sure(pair[1].span));
            }
        }
    })
}

/// An `else` that a line break parts from the `if` it leads into.
pub(super) fn suspicious_else_formatting(root: &SyntaxNode) -> Vec<Found> {
    walk(root, &mut |node, found| {
        if node.kind != "ifExpression" {
            return;
        }
        let parts = code(node);
        if let [.., keyword, next] = parts.as_slice()
            && keyword.kind == "'else'"
            && if_of(next).is_some()
            && next.span.start_line() > keyword.span.end_line()
        {
            found.push(Found::sure(keyword.span));
        }
    })
}

/// An assignment written `a =- b`, which reads as the compound `a -= b`.
pub(super) fn suspicious_assignment_formatting(root: &SyntaxNode) -> Vec<Found> {
    walk(root, &mut |node, found| {
        if let Some((left, operator, right)) = binary(node)
            && symbol(operator) == "="
            && spaced_unary(left, operator, right)
        {
            found.push(Found::sure(operator.span));
        }
    })
}

/// A binary operator written right before a spaced unary one, as in `a <- b`, which reads as an arrow or a compound operator.
pub(super) fn suspicious_unary_op_formatting(root: &SyntaxNode) -> Vec<Found> {
    walk(root, &mut |node, found| {
        if let Some((left, operator, right)) = binary(node)
            && matches!(symbol(operator).as_str(), "<" | "<=" | ">" | ">=" | "==" | "!=" | "+" | "*" | "/" | "%")
            && spaced_unary(left, operator, right)
        {
            found.push(Found::sure(operator.span));
        }
    })
}

/// Whether `right` is a `-`, `!` or `*` unary expression that touches the operator, with a gap before the operator and a gap
/// between the unary operator and its operand.
fn spaced_unary(left: &SyntaxNode, operator: &SyntaxNode, right: &SyntaxNode) -> bool {
    let parts = code(right);
    let [sign, operand] = parts.as_slice() else { return false };
    let on_line = operator.span.end_line() == sign.span.start_line() && sign.span.end_line() == operand.span.start_line();
    let touching = sign.span.start_column() == operator.span.end_column() + 1;
    let gap_after = operand.span.start_column() > sign.span.end_column() + 1;
    let gap_before = left.span.end_line() < operator.span.start_line() || left.span.end_column() + 1 < operator.span.start_column();
    matches!(symbol(sign).as_str(), "-" | "!" | "*") && on_line && touching && gap_after && gap_before
}

/// The `if` expression that a statement or wrapper holds alone.
fn if_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "ifExpression" {
        return Some(node);
    }
    match node.children.as_slice() {
        [only] => if_of(only),
        _ => None,
    }
}

fn walk(root: &SyntaxNode, visit: &mut impl FnMut(&SyntaxNode, &mut Vec<Found>)) -> Vec<Found> {
    let mut found = Vec::new();
    descend(root, visit, &mut found);
    found
}

fn descend(node: &SyntaxNode, visit: &mut impl FnMut(&SyntaxNode, &mut Vec<Found>), found: &mut Vec<Found>) {
    visit(node, found);
    node.children.iter().for_each(|child| descend(child, visit, found));
}
