//! The Kotlin checks of detekt's rule sets for potential bugs and coroutines: statements that never
//! run or do nothing, empty ranges, rethrown exceptions, and the checks that read type facts.
mod class_guard;
pub mod nullable_uses;
pub mod nullness;
pub mod platform;
pub mod declared;
pub mod statements;
pub mod suspend;
pub mod null_checks;
pub mod raw_strings;
pub mod redundant_branches;
pub mod typed;

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

/// The kind of a postfix expression.
const POSTFIX: &str = "postfixUnaryExpression";
/// The kind of an atomic expression.
const ATOMIC: &str = "atomicExpression";
/// The kind of a postfix operation.
const OPERATION: &str = "postfixUnaryOperation";

/// The first child of `node` of `kind`.
fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

/// The nodes below `root`, `root` included, whose kind is `kind`, in source order.
fn nodes<'a>(root: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    visits(root, &|k| k == kind)
        .into_iter()
        .map(|visit| visit.node)
        .collect()
}
