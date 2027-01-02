//! Control statements without a block.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

const STATEMENT: &str = "statement";

const CONTROLS: [&str; 4] = ["'if'", "'for'", "'while'", "'do'"];

fn before_body(children: &[SyntaxNode], index: usize) -> usize {
    let mut before = index.saturating_sub(1);
    while before > 0
        && !children[before].kind.starts_with('\'')
        && children[before].kind != STATEMENT
    {
        before -= 1;
    }
    before
}

fn allowed_body(children: &[SyntaxNode], index: usize, else_if: bool) -> bool {
    let parts = &children[index].children;
    let block = parts.first().is_some_and(|p| p.kind == "block");
    let chained = else_if
        && index > 0
        && children[before_body(children, index)].kind == "'else'"
        && parts.first().is_some_and(|p| p.kind == "'if'");
    block || chained
}

fn has_bare_body(node: &SyntaxNode) -> bool {
    let children = &node.children;
    let Some(first) = children
        .first()
        .filter(|f| CONTROLS.contains(&f.kind.as_str()))
    else {
        return false;
    };
    let else_if = first.kind == "'if'";
    (0..children.len())
        .any(|i| children[i].kind == STATEMENT && !allowed_body(children, i, else_if))
}

/// A control statement whose body is not a block.
pub fn control_body_braces() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .map(|v| v.node)
            .filter(|n| has_bare_body(n))
            .map(|n| Hit::at(n.span))
            .collect()
    })
}
