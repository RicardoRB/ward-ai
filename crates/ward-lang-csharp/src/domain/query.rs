//! Whether a place is code that is translated, not run: the body of a lambda or of a query
//! expression that a query provider receives as an expression tree.

use super::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;

/// The kinds of node a lambda is wrapped in on its way to the place that takes it.
const AROUND_A_LAMBDA: [&str; 8] = [
    "expression",
    "non_assignment_expression",
    "argument_value",
    "argument",
    "argument_list",
    "variable_initializer",
    "local_variable_initializer",
    "property_body",
];

/// The nodes from `root` down to the deepest one that holds all of `span`.
pub(crate) fn path_to<'a>(root: &'a SyntaxNode, span: &Span) -> Vec<&'a SyntaxNode> {
    let mut path = vec![root];
    let mut node = root;
    while let Some(inner) = node.children.iter().find(|child| holds(&child.span, span)) {
        path.push(inner);
        node = inner;
    }
    path
}

fn holds(outer: &Span, inner: &Span) -> bool {
    (outer.start_line(), outer.start_column()) <= (inner.start_line(), inner.start_column())
        && (inner.end_line(), inner.end_column()) <= (outer.end_line(), outer.end_column())
}

/// Whether some node of `path` is a lambda or a query clause that becomes an expression tree.
pub(crate) fn translated(path: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    (0..path.len()).any(|at| match path[at].kind.as_str() {
        "lambda_expression" => passed_to_query(&path[..at], types) || declared_as_expression(&path[..at]),
        "query_expression" => from_query(path[at], types),
        _ => false,
    })
}

/// Whether the lambda under `above` is an argument of a call on a query.
fn passed_to_query(above: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    let call = above.iter().rev().find(|node| !AROUND_A_LAMBDA.contains(&node.kind.as_str()) && node.children.len() > 1);
    let Some([callee, open, ..]) = call.map(|node| node.children.as_slice()) else { return false };
    let [receiver, dot, ..] = callee.children.as_slice() else { return false };
    text(open) == "(" && text(dot) == "." && types.is_query(&receiver.span)
}

/// Whether the lambda under `above` is the value of something declared as `Expression<…>`.
fn declared_as_expression(above: &[&SyntaxNode]) -> bool {
    for node in above.iter().rev() {
        let written = match node.kind.as_str() {
            "local_variable_declaration" => child(node, "local_variable_type"),
            "field_declaration" | "property_declaration" => child(node, "type_"),
            "method_declaration" => child(node, "return_type"),
            "method_body" | "local_variable_declarator" | "variable_declarator" | "variable_declarators" => continue,
            kind if AROUND_A_LAMBDA.contains(&kind) || node.children.len() == 1 => continue,
            _ => return false,
        };
        let written = written.map(text).unwrap_or_default();
        let head = written.split('<').next().unwrap_or_default();
        return written.contains('<') && head.rsplit('.').next() == Some("Expression");
    }
    false
}

/// Whether the `from` of the query expression reads a query.
fn from_query(query: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    child(query, "from_clause").and_then(|from| child(from, "expression")).is_some_and(|source| types.is_query(&source.span))
}
