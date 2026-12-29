//! What the checks that also read what a file writes share.

use crate::domain::checks::written::syntax::{joined, unwrap};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Whether the file narrows the name `name` somewhere, with `typeof`, `instanceof` or
/// `Array.isArray`: the type written for it may then not be its type at a use.
pub(super) fn is_narrowed(root: &SyntaxNode, name: &str) -> bool {
    let mut work = vec![root];
    while let Some(node) = work.pop() {
        if narrows(node, name) {
            return true;
        }
        work.extend(&node.children);
    }
    false
}

fn narrows(node: &SyntaxNode, name: &str) -> bool {
    let is_name = |part: &SyntaxNode| joined(unwrap(part)) == name;
    match node.children.as_slice() {
        [operator, value] if operator.kind == "'typeof'" => is_name(value),
        [value, operator, _] if operator.kind == "'instanceof'" => is_name(value),
        [callee, arguments] if arguments.kind == super::ARGUMENTS && joined(callee) == "Array.isArray" => {
            crate::domain::checks::written::syntax::arguments(arguments).iter().any(|(value, _)| is_name(value))
        }
        _ => false,
    }
}
