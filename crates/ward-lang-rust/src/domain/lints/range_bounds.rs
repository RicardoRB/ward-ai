//! A range whose type something else fixes. The other range type only serves where the range is iterated, indexes,
//! or is the receiver of a method, in parentheses or not.
use crate::domain::trees::{child, is_token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The children of an expression in parentheses: the two and what they hold.
const IN_PARENTHESES: usize = 3;

/// The ranges of the file that stand anywhere else.
pub fn ranges_of_fixed_type(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, false, &mut found);
    found
}

/// `free` is whether the place of `node` takes either range type.
fn visit(node: &SyntaxNode, free: bool, found: &mut Vec<Span>) {
    let is_range = node.children.iter().any(|c| is_token(c, "'..'") || is_token(c, "'..='"));
    if is_range && !free {
        found.push(node.span);
    }
    // Parentheses, and a node that only wraps another, stand where it stands.
    let around = node.children.len() == 1
        || node.children.len() == IN_PARENTHESES && node.children.first().is_some_and(|c| c.kind == "'('");
    let indexes = child(node, "'['").is_some();
    let calls = child(node, "pathExprSegment").is_some() && child(node, "'('").is_some();
    let mut after_in = false;
    for (at, one) in node.children.iter().enumerate() {
        let takes_either = around && free || after_in || indexes && at > 0 || calls && at == 0;
        after_in |= node.kind == "iteratorLoopExpression" && one.kind == "'in'";
        visit(one, takes_either, found);
    }
}
