//! `equals` on a value that may be `null` with a literal as argument.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

const EXPRESSION: &str = "expression";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn open_parenthesis(node: &SyntaxNode) -> ward_analysis_api::domain::ir::Span {
    kids(node, "methodCall")
        .into_iter()
        .flat_map(|c| kids(c, "arguments"))
        .flat_map(|a| kids(a, "'('"))
        .map(|p| p.span)
        .next()
        .unwrap_or(node.span)
}

/// A call such as `value.equals("literal")`, which reads better as `"literal".equals(value)`.
pub fn equals_avoid_null(ignore_case: bool) -> FindBoxed {
    let call =
        pattern("(?s)[^\"]*\\.(equals|equalsIgnoreCase)\\((?:\"(?:[^\"\\\\]|\\\\.)*+\"\\+?)+\\)");
    Box::new(move |root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|n| n.children.iter().any(|c| c.kind == "'.'"))
            .filter(|n| {
                call.whole_captures(&text(n))
                    .is_some_and(|found| !(ignore_case && found.text(1) == "equalsIgnoreCase"))
            })
            .map(|n| Hit::at(open_parenthesis(n)))
            .collect()
    })
}
