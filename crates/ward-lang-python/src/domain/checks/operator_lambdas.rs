//! Lambdas that an operator function replaces.
use super::helpers::{bare_name, of_kinds, unwrap_any};
use super::support::Hit;
use super::statement_readers::is_token;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

const OPERATORS: [&str; 20] =
    ["+", "-", "*", "/", "//", "%", "**", "@", "&", "|", "^", "<<", ">>", "==", "!=", "<", "<=", ">", ">=", "in"];

/// A lambda of two parameters that applies one binary operator to them in order.
#[must_use]
pub fn reimplemented_operator(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["lambdef"])
        .into_iter()
        .filter(|visit| {
            let [_, parameters, colon, body] = visit.node.children.as_slice() else { return false };
            let names: Vec<String> = leaves(parameters).into_iter().filter(|l| l.kind == "NAME").map(text).collect();
            let plain = parameters.kind == "varargslist" && text(parameters).matches(['=', '*']).count() == 0;
            let operation = unwrap_any(body);
            let [left, operator, right] = operation.children.as_slice() else { return false };
            let operand = |node: &SyntaxNode, name: &String| bare_name(node).as_ref() == Some(name);
            is_token(colon, ":")
                && plain
                && names.len() == 2
                && OPERATORS.contains(&text(operator).as_str())
                && text(operator) != "in"
                && operand(left, &names[0])
                && operand(right, &names[1])
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
