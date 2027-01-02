//! An array element that looks like two elements run together: a binary `-`, `*` or `&&` that starts its operator on
//! a line after its left operand, where a unary operator of the next element was probably meant.
use super::Found;
use crate::domain::trees::{children, find};
use ward_analysis_api::domain::ir::SyntaxNode;

const OPERATORS: [&str; 3] = ["'-'", "'*'", "'&&'"];

/// An array element split across lines at a `-`, `*` or `&&`, where a comma may be missing.
pub(crate) fn possible_missing_comma(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    if node.kind == "arrayElements" {
        found.extend(children(node, "expression").filter_map(broken_element));
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// The operator of an element that splits as `left` and `op right`, where the operator starts a later line.
fn broken_element(element: &SyntaxNode) -> Option<Found> {
    let [left, operator, _] = element.children.as_slice() else { return None };
    let starts_line = left.kind == "expression" && operator.span.start_line() > left.span.end_line();
    (OPERATORS.contains(&operator.kind.as_str()) && starts_line && find(left, "comment").is_none())
        .then(|| Found::sure(operator.span))
}
