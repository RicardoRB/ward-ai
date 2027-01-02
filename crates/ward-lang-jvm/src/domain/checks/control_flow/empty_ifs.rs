//! `if` with an empty body.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

/// The children of `if (condition) body`.
const IF_STATEMENT_PARTS: usize = 5;

fn is_empty_body(body: &SyntaxNode) -> bool {
    let [only] = body.children.as_slice() else {
        return false;
    };
    only.kind == "';'"
        || (only.kind == "block" && !only.children.iter().any(|c| c.kind == "blockStatement"))
}

/// An `if` without `else` whose body is empty.
pub fn empty_if() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "statement")
            .into_iter()
            .map(|v| v.node)
            .filter(|s| {
                s.children.len() == IF_STATEMENT_PARTS
                    && s.children[0].kind == "'if'"
                    && is_empty_body(&s.children[4])
            })
            .map(|s| Hit::at(s.span))
            .collect()
    })
}
