//! Literals in `if` conditions.
use crate::domain::tree_shapes::PARENTHESIZED_PARTS;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const STATEMENT: &str = "statement";

const EXPRESSION: &str = "expression";

fn single(node: &SyntaxNode) -> Option<&SyntaxNode> {
    (node.children.len() == 1).then(|| &node.children[0])
}

fn parenthesized(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let primary = single(expression).filter(|_| expression.kind == EXPRESSION)?;
    (primary.kind == "primary" && primary.children.len() == PARENTHESIZED_PARTS).then(|| &primary.children[1])
}

fn unwrap(expression: &SyntaxNode) -> &SyntaxNode {
    let mut current = expression;
    while let Some(inner) = parenthesized(current) {
        current = inner;
    }
    current
}

fn literal_of(operand: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = unwrap(operand);
    let primary = single(inner).filter(|_| inner.kind == EXPRESSION)?;
    let literal = single(primary).filter(|_| primary.kind == "primary")?;
    (literal.kind == "literal").then_some(literal)
}

/// A literal operand of an `if` condition that is not in the ignored list.
pub fn if_literal(ignored: BTreeSet<String>) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .map(|v| v.node)
            .filter(|s| s.children.len() > 2 && s.children[0].kind == "'if'")
            .flat_map(|s| unwrap(&s.children[2]).children.iter().collect::<Vec<_>>())
            .filter_map(literal_of)
            .filter(|literal| {
                let written = text(literal);
                !matches!(written.as_str(), "null" | "true" | "false")
                    && !ignored.contains(&written)
                    && !ignored.contains(written.trim_end_matches(['l', 'L']))
            })
            .map(|literal| Hit::with(literal.span, text(literal)))
            .collect()
    })
}
