//! Methods marked `@InlineMe`.
use crate::domain::checks::jnodes::{annotation_simple_name, annotation_texts, kid, kids, members_of, name};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

fn statement_count(method: &SyntaxNode) -> usize {
    kid(method, "methodBody")
        .and_then(|body| kid(body, "block"))
        .map_or(0, |block| kids(block, "blockStatement").len())
}

/// A method marked `@InlineMe` whose body has more than one statement.
pub fn inline_me() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| {
            matches!(
                k,
                "classDeclaration" | "enumDeclaration" | "recordDeclaration"
            )
        }) {
            hits.extend(
                members_of(visit.node)
                    .into_iter()
                    .filter(|m| m.node.kind == members::METHOD)
                    .filter(|m| {
                        annotation_texts(m.holder)
                            .iter()
                            .any(|a| annotation_simple_name(a) == "InlineMe")
                    })
                    .filter(|m| statement_count(m.node) > 1)
                    .map(|m| Hit::with(m.node.span, name(m.node))),
            );
        }
        hits
    })
}
