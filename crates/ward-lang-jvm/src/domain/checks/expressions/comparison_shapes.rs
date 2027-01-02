//! Comparisons and assertions written with literals.
use crate::domain::checks::node_readers::{has, literal_of};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaves, text, visits};

const EXPRESSION: &str = "expression";

const STATEMENT: &str = "statement";

const EQUALITY: [&str; 2] = ["'=='", "'!='"];

fn is_literal(expression: &SyntaxNode) -> bool {
    literal_of(expression).is_some()
}

/// A literal, or a number literal with a sign.
fn is_constant(expression: &SyntaxNode) -> bool {
    let signed = expression.children.len() == 2
        && matches!(expression.children[0].kind.as_str(), "'-'" | "'+'")
        && is_literal(&expression.children[1]);
    is_literal(expression) || signed
}

fn is_boolean_literal(expression: &SyntaxNode) -> bool {
    literal_of(expression).is_some_and(|l| leaves(l).iter().any(|t| t.kind == "BOOL_LITERAL"))
}

/// The two operands of an `==` or `!=` expression.
fn equality_operands(expression: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    let [left, operator, right] = expression.children.as_slice() else {
        return None;
    };
    (EQUALITY.contains(&operator.kind.as_str()) && left.kind == EXPRESSION && right.kind == EXPRESSION)
        .then_some((left, right))
}

/// A comparison that puts a constant on the left and something else on the right.
pub fn yoda_condition() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| equality_operands(e).is_some_and(|(l, r)| is_constant(l) && !is_constant(r)))
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

/// A comparison of an expression with `true` or `false`.
pub fn boolean_literal_comparison() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|e| {
                equality_operands(e).is_some_and(|(l, r)| is_boolean_literal(l) != is_boolean_literal(r))
            })
            .map(|e| Hit::at(e.span))
            .collect()
    })
}

/// An `assert` whose condition is the literal `false`.
pub fn assert_false() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .map(|v| v.node)
            .filter(|s| has(s, "'assert'") && s.children.get(1).is_some_and(|c| is_literal(c) && text(c) == "false"))
            .map(|s| Hit::at(s.span))
            .collect()
    })
}
