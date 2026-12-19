//! Checks of comparisons: two literals, `type(x) == type(None)` and a membership test in an empty literal.
use super::helpers::{of_kinds, unwrap_any};
use super::statements::words;
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

fn is_constant(node: &SyntaxNode) -> bool {
    let leaf = unwrap_any(node);
    matches!(leaf.kind.as_str(), "NUMBER" | "STRING") || matches!(text(leaf).as_str(), "True" | "False" | "None") && leaf.children.is_empty()
}

fn comparisons(root: &SyntaxNode, keep: impl Fn(&[String], &[String], &[String]) -> bool) -> Vec<Hit> {
    of_kinds(root, &["comparison"])
        .into_iter()
        .filter(|v| {
            let [left, operator, right] = v.node.children.as_slice() else { return false };
            keep(&words(left), &words(operator), &words(right))
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// A comparison of two literals, whose result is fixed.
#[must_use]
pub fn comparison_of_constant(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["comparison"])
        .into_iter()
        .filter(|v| {
            let [left, operator, right] = v.node.children.as_slice() else { return false };
            matches!(words(operator).join(" ").as_str(), "==" | "!=" | "<" | ">" | "<=" | ">=")
                && is_constant(left)
                && is_constant(right)
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn type_call(tokens: &[String]) -> bool {
    tokens.starts_with(&["type".to_owned(), "(".to_owned()]) && tokens.last().is_some_and(|w| w == ")")
}

/// `type(x) == type(None)`, which `x is None` states.
#[must_use]
pub fn type_none_comparison(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let none = ["type", "(", "None", ")"];
    comparisons(root, |left, operator, right| {
        matches!(operator.join(" ").as_str(), "==" | "!=" | "is" | "is not")
            && type_call(left)
            && type_call(right)
            && (left == none || right == none)
    })
}

/// A membership test against an empty literal, which never holds or always holds.
#[must_use]
pub fn in_empty_collection(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    const EMPTY: [&[&str]; 5] = [&["[", "]"], &["(", ")"], &["{", "}"], &["set", "(", ")"], &["frozenset", "(", ")"]];
    comparisons(root, |_, operator, right| {
        matches!(operator.join(" ").as_str(), "in" | "not in") && EMPTY.iter().any(|e| right == *e)
    })
}
