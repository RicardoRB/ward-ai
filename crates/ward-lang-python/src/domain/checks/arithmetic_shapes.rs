//! Arithmetic written the long way: `sum(lists, [])` and `x = x + 1`.
use super::batch14::is_keyword;
use super::helpers::{bare_name, is_token, of_kinds, unwrap_any};
use super::resolved_calls::{calls, no_splat};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

/// `sum(lists, [])`, which copies the growing list on each step.
#[must_use]
pub fn quadratic_list_summation(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let empty = ["[".to_owned(), "]".to_owned()];
    calls(root, unit, |call, name| {
        name == "sum"
            && no_splat(call)
            && call.arguments.iter().filter(|a| !is_keyword(a)).nth(1).is_some_and(|a| a == &empty)
    })
}

/// `x = x + 1`, which `x += 1` writes.
#[must_use]
pub fn non_augmented_assignment(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    const OPERATORS: [&str; 10] = ["+", "-", "*", "/", "//", "%", "**", "<<", ">>", "|"];
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|v| {
            let [target, equals, value] = v.node.children.as_slice() else { return false };
            let [left, operator, right] = unwrap_any(value).children.as_slice() else { return false };
            is_token(equals, "=")
                && bare_name(target).is_some_and(|n| bare_name(left).as_ref() == Some(&n))
                && OPERATORS.contains(&text(operator).as_str())
                && matches!(unwrap_any(right).kind.as_str(), "NUMBER" | "STRING")
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}
