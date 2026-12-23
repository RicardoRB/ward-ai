//! A `return` that leaves a `finally` block. One that only leaves a lambda or a function written
//! inside the block stays in it.

use super::{Options, child};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// Each `return` of a `finally` block that leaves the block.
#[must_use]
pub fn return_from_finally(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == "jumpExpression")
        .into_iter()
        .filter(|visit| {
            let written = visit.node.children.first().map(leaf_text).unwrap_or_default();
            written.starts_with("return") && {
                let finally = visit.ancestors.iter().rposition(|a| a.kind == "finallyBlock");
                finally.is_some_and(|at| !stays_inside(&visit.ancestors[at..], written.strip_prefix("return@")))
            }
        })
        .map(|visit| RuleMatch::at(visit.node.span, options.say("")))
        .collect()
}

/// Whether something between the `finally` block, `path[0]`, and the `return` is what it leaves.
fn stays_inside(path: &[&SyntaxNode], label: Option<&str>) -> bool {
    path.iter().enumerate().any(|(at, node)| match node.kind.as_str() {
        "anonymousFunction" => true,
        "functionDeclaration" => label.is_none_or(|label| child(node, "identifier").is_some_and(|name| text(name) == label)),
        "functionLiteral" => label.is_some_and(|label| lambda_has_label(&path[..=at], label)),
        _ => false,
    })
}

/// Whether the last node of `path`, a lambda, is named `label`: by `label@` before it, or else by
/// the function it is passed to.
fn lambda_has_label(path: &[&SyntaxNode], label: &str) -> bool {
    let written = format!("{label}@");
    let explicit = path.iter().any(|node| node.children.iter().any(|c| c.kind.contains("abel") && text(c) == written));
    explicit || callee(path).is_some_and(|name| name == label)
}

/// The name of the function whose call holds the last node of `path`.
fn callee(path: &[&SyntaxNode]) -> Option<String> {
    let at = path.iter().rposition(|node| node.kind == "postfixUnaryExpression")?;
    let holder = *path.get(at + 1)?;
    let index = path[at].children.iter().position(|c| std::ptr::eq(c, holder))?;
    let before = &path[at].children[..index];
    let name = before.iter().rev().find(|part| child(part, "callSuffix").is_none())?;
    Some(text(name).trim_start_matches(['?', '.']).to_owned())
}
