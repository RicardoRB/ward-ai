//! The finders that read lambdas and `when` branches: the implicit `it` of a lambda that spans
//! lines, and braces around a one-line branch.
use super::{Options, child};
use crate::domain::checks::kotlin::support::{descendants, text_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::RuleMatch;

/// A lambda that spans several lines, declares no parameter and reads the implicit `it`.
#[must_use]
pub fn multiline_lambda_it_parameter(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == "functionLiteral")
        .into_iter()
        // Inside a lambda with an implicit `it` of its own, an `it` may belong to that one, as the
        // lambda here may take no parameter, which the syntax cannot tell.
        .filter(|visit| visit.ancestors.iter().all(|a| a.kind != "functionLiteral" || child(a, "lambdaParameters").is_some()))
        .map(|visit| visit.node)
        .filter(|lambda| {
            child(lambda, "lambdaParameters").is_none()
                && lambda.span.start_line() != lambda.span.end_line()
                && reads_it(lambda)
        })
        .map(|lambda| RuleMatch::at(lambda.span, options.say("")))
        .collect()
}

/// Whether the body reads `it` itself: a nested lambda without parameters has an `it` of its own.
fn reads_it(lambda: &SyntaxNode) -> bool {
    lambda
        .children
        .iter()
        .filter(|c| c.kind == "statements")
        .any(|statements| names_it(statements, false))
}

/// Whether `node` reads `it`; `member` is true where the node names a member after a dot.
fn names_it(node: &SyntaxNode, member: bool) -> bool {
    let mut parts = node.children.iter().filter(|c| c.kind != "NL");
    let after_dot = parts.next().is_some_and(|c| c.kind == "memberAccessOperator");
    match node.kind.as_str() {
        "functionLiteral" if child(node, "lambdaParameters").is_none() => false,
        "simpleIdentifier" => !member && node.children.first().is_some_and(|name| text_of(name) == "it"),
        "postfixUnaryOperation" => node.children.iter().filter(|c| c.kind != "NL").enumerate().any(|(at, c)| names_it(c, after_dot && at == 1)),
        "postfixUnaryExpression" => node.children.iter().enumerate().any(|(at, c)| names_it(c, member && at == 0)),
        _ => node.children.iter().any(|c| names_it(c, member && node.children.len() == 1)),
    }
}

/// A `when` branch whose single statement is in braces that open and close on one line.
#[must_use]
pub fn braces_on_when_statements(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == "whenEntry")
        .into_iter()
        .filter_map(|visit| child(visit.node, "controlStructureBody").and_then(|body| child(body, "block")))
        .filter(|block| {
            block.span.start_line() == block.span.end_line()
                && child(block, "statements").is_some_and(|list| {
                    descendants(list).iter().filter(|n| n.kind == "statement").count() == 1
                })
        })
        .map(|block| RuleMatch::at(block.span, options.say("")))
        .collect()
}
