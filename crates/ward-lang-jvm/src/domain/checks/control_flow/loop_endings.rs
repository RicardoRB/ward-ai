//! Loop bodies that end in a jump.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const STATEMENT: &str = "statement";

fn is_loop(node: &SyntaxNode) -> bool {
    node.kind == STATEMENT
        && node
            .children
            .first()
            .is_some_and(|p| matches!(p.kind.as_str(), "'for'" | "'while'" | "'do'"))
}

/// The name of the `continue` statement `node`, or `Some("")` for a bare one.
fn continue_label(node: &SyntaxNode) -> Option<String> {
    (node.kind == STATEMENT && node.children.first().is_some_and(|c| c.kind == "'continue'"))
        .then(|| node.children.get(1).filter(|c| c.kind == "identifier").map(text))
        .map(Option::unwrap_or_default)
}

/// Whether a `continue` below `node` goes back to the loop labelled `label` (if any): one that
/// names the label, or a bare one that no nested loop catches (`nested` once one is entered).
fn continues_loop(node: &SyntaxNode, label: Option<&str>, nested: bool) -> bool {
    node.children.iter().any(|child| match continue_label(child) {
        Some(name) if name.is_empty() => !nested,
        Some(name) => Some(name.as_str()) == label,
        None => continues_loop(child, label, nested || is_loop(child)),
    })
}

/// A loop whose body ends in `break`, `continue` or `return`.
pub fn loop_ends_with_branch() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .filter(|v| {
                let label = v
                    .parent()
                    .filter(|p| {
                        p.children.len() >= 2 && p.children[0].kind == "identifier"
                    })
                    .map(|p| text(&p.children[0]));
                !continues_loop(v.node, label.as_deref(), false)
            })
            .map(|v| v.node)
            .filter(|node| {
                let parts = &node.children;
                if !parts
                    .first()
                    .is_some_and(|p| matches!(p.kind.as_str(), "'for'" | "'while'" | "'do'"))
                {
                    return false;
                }
                let Some(body) = parts.iter().find(|p| p.kind == STATEMENT) else {
                    return false;
                };
                let Some(block) = body.children.first().filter(|b| b.kind == "block") else {
                    return false;
                };
                kids(block, "blockStatement")
                    .last()
                    .and_then(|last| {
                        last.children
                            .iter()
                            .find(|c| c.kind == STATEMENT && !c.children.is_empty())
                    })
                    .is_some_and(|inner| {
                        matches!(
                            inner.children[0].kind.as_str(),
                            "'break'" | "'continue'" | "'return'"
                        )
                    })
            })
            .map(|node| Hit::at(node.span))
            .collect()
    })
}
