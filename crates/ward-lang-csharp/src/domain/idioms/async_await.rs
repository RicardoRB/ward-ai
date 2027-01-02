//! `async-method-without-await`: an `async` method, local function or lambda whose body holds no
//! `await`, `await foreach` or `await using` of its own and is no async iterator. What a nested
//! function awaits does not count for the one around it.

use crate::domain::syntax::{child, text};
use crate::domain::typed::DEFERRED;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("async-method-without-await", async_method_without_await),
];

#[must_use]
pub fn async_method_without_await(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    if let Some((_, at)) = async_function(node).filter(|(body, _)| !suspends(body)) {
        found.push(at);
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// The body of an `async` function and the place to report it.
fn async_function(node: &SyntaxNode) -> Option<(&SyntaxNode, Span)> {
    match node.kind.as_str() {
        "member_declaration" if node.children.iter().any(|c| c.kind == "modifier" && text(c) == "async") => {
            let method = child(child(node, "member_body")?, "method_declaration")?;
            Some((child(method, "method_body")?, child(method, "member_name")?.span))
        }
        "local_function_declaration" if child(node, "local_function_modifier").is_some_and(|m| text(m) == "async") => Some((child(node, "method_body")?, child(node, "identifier")?.span)),
        "lambda_expression" => {
            let modifier = child(node, "lambda_modifier").filter(|m| text(m) == "async")?;
            Some((child(node, "anonymous_function_body")?, modifier.span))
        }
        _ => None,
    }
}

/// Whether the body awaits, or yields, outside any function nested in it.
fn suspends(node: &SyntaxNode) -> bool {
    node.children.iter().any(|c| {
        if c.children.is_empty() {
            return c.fields.get("text").is_some_and(|t| t == "await");
        }
        if c.kind == "yield_statement" || misread_await(c) {
            return true;
        }
        !DEFERRED.contains(&c.kind.as_str()) && suspends(c)
    })
}

/// `await Call();` reads as a local function named `Call` whose return type is `await`.
fn misread_await(node: &SyntaxNode) -> bool {
    node.kind == "local_function_declaration" && child(node, "return_type").is_some_and(|t| text(t) == "await")
}
