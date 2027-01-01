//! The calls in conditions that get the object of a member subject: such a call may be a type
//! guard, which narrows what a later `switch` compares on that object.

use crate::domain::checks::written::syntax::{arguments, joined, peeled};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::leaf_text;

/// The objects that a member subject is read through: `a` and `a.b` of `a.b.c`.
pub(super) fn objects(subject: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    let mut at = peeled(subject);
    while let Some(object) = object_of(at) {
        at = peeled(object);
        found.push(joined(at));
    }
    found
}

fn object_of(member: &SyntaxNode) -> Option<&SyntaxNode> {
    match member.children.as_slice() {
        [object, dot, ..] if matches!(dot.kind.as_str(), "'.'" | "'?.'" | "'['") => Some(object),
        _ => None,
    }
}

/// What the call `node` gets as its arguments, none for another node.
pub(super) fn given(node: &SyntaxNode) -> Vec<String> {
    match node.children.as_slice() {
        [_, list] if list.kind == "arguments" => arguments(list).into_iter().map(|(value, _)| joined(peeled(value))).collect(),
        _ => Vec::new(),
    }
}

/// Whether `node`, below `ancestors`, is part of a condition: the test of an `if`, a loop or a
/// conditional, or the left side of `&&` and `||`.
pub(super) fn in_a_condition(node: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let mut child = node;
    for parent in ancestors.iter().rev() {
        if is_condition(parent, child) {
            return true;
        }
        child = parent;
    }
    false
}

fn is_condition(parent: &SyntaxNode, child: &SyntaxNode) -> bool {
    match parent.kind.as_str() {
        "ifStatement" => child.kind == "expressionSequence",
        "iterationStatement" => is_loop_test(parent, child),
        _ => match parent.children.as_slice() {
            [test, mark, ..] if matches!(mark.kind.as_str(), "'?'" | "'&&'" | "'||'") => std::ptr::eq(test, child),
            _ => false,
        },
    }
}

/// The test of `while`, `do` or `for (;;)`; the list of a `for ... of` is no test.
fn is_loop_test(statement: &SyntaxNode, child: &SyntaxNode) -> bool {
    if child.kind != "expressionSequence" {
        return false;
    }
    let parts = &statement.children;
    if parts.first().is_none_or(|first| leaf_text(first) != "for") {
        return true;
    }
    let first_end = parts.iter().position(|part| leaf_text(part) == ";");
    first_end.and_then(|at| parts.get(at + 1)).is_some_and(|test| std::ptr::eq(test, child))
}
