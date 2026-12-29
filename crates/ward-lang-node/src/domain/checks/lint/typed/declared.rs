//! What the checks that also read what a file writes share.

use crate::domain::checks::written::syntax::{arguments, joined, unwrap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves};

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

/// Whether a test of the file passes `name` to an imported function, which may be a type guard
/// that cannot be resolved. Only for a name whose type the facts do not give: a use that no guard
/// narrows has a type fact.
pub(super) fn is_guarded(root: &SyntaxNode, name: &str) -> bool {
    let imports = crate::domain::scopes::import_bindings(root);
    let imported = |callee: &SyntaxNode| leaves(callee).first().is_some_and(|first| imports.iter().any(|(local, ..)| local == leaf_text(first)));
    let mut work = vec![root];
    while let Some(node) = work.pop() {
        if tested(node).iter().any(|test| passes(test, name, &imported)) {
            return true;
        }
        work.extend(&node.children);
    }
    false
}

/// The parts of `node` that it tests.
fn tested(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    if matches!(node.kind.as_str(), "ifStatement" | "iterationStatement") {
        return node.children.iter().filter(|child| child.kind == "expressionSequence").collect();
    }
    match node.children.as_slice() {
        [left, operator, right] if matches!(operator.kind.as_str(), "'&&'" | "'||'") => vec![left, right],
        [operator, operand] if operator.kind == "'!'" => vec![operand],
        [test, question, _, _, _] if question.kind == "'?'" => vec![test],
        _ => Vec::new(),
    }
}

/// Whether a call in `test` of an imported function takes `name` as an argument.
fn passes(test: &SyntaxNode, name: &str, imported: &impl Fn(&SyntaxNode) -> bool) -> bool {
    let takes = matches!(test.children.as_slice(), [callee, list] if list.kind == super::ARGUMENTS
        && imported(callee) && arguments(list).iter().any(|(value, _)| joined(unwrap(value)) == name));
    takes || test.children.iter().any(|child| passes(child, name, imported))
}
