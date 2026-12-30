//! Statements that say nothing: a handler with an empty body and no word on why, and a `;` with no
//! statement after it.
use super::file_comments::comments;
use super::helpers::{of_kinds, spells};
use super::returns::statement_leaves;
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// Names that say the error is ignored on purpose.
pub(super) fn says_ignored(name: &str) -> bool {
    name == "_" || name.starts_with("ignore") || name.starts_with("expected")
}

/// The name after `as` of an `except` clause.
pub(super) fn bound_name(clause: &SyntaxNode) -> Option<String> {
    let mut after = leaves(clause).into_iter().skip_while(|leaf| !spells(leaf, "as")).skip(1);
    after.next().map(text)
}

/// Whether the body of a handler is one `pass` or `...` alone.
fn does_nothing(body: &SyntaxNode) -> bool {
    matches!(statement_leaves(body).as_slice(), [only] if matches!(text(only).as_str(), "pass" | "..."))
}

/// A `try` with a handler whose body does nothing, unless a comment inside it or the name it binds
/// says that this is meant.
#[must_use]
pub fn empty_handler(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let commented: Vec<usize> = comments(root, unit).iter().map(|comment| comment.line).collect();
    of_kinds(root, &["try_stmt"])
        .into_iter()
        .filter(|visit| {
            let parts = &visit.node.children;
            parts.iter().enumerate().any(|(at, clause)| {
                let handler = clause.kind == "except_clause" || spells(clause, "except");
                let body = parts.get(at + 2).filter(|body| handler && does_nothing(body));
                body.is_some_and(|body| {
                    let last = statement_leaves(body).last().map_or(0, |last| last.span.end_line());
                    let lines = clause.span.start_line()..=last;
                    !bound_name(clause).is_some_and(|name| says_ignored(&name))
                        && !commented.iter().any(|line| lines.contains(line))
                })
            })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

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
