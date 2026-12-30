//! A `;` with no statement after it separates nothing.
use super::helpers::{of_kinds, spells};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

/// A `;` that separates two statements; one that only ends a line is ignored.
#[must_use]
pub fn statements_on_one_line(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["simple_stmts"])
        .into_iter()
        .filter(|visit| {
            let mut pairs = visit.node.children.windows(2);
            pairs.any(|pair| spells(&pair[0], ";") && !text(&pair[1]).trim().is_empty())
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
