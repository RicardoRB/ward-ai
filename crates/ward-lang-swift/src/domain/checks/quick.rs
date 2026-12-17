//! `swift-quick-discouraged-call`: a call or object creation directly in the body of a Quick
//! `describe`, `context` or `sharedExamples` closure, which runs while the examples are collected.
use super::trees::{child, descendants, has_token, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const GROUPS: &[&str] = &["describe", "context", "sharedExamples", "fdescribe", "xdescribe", "fcontext", "xcontext"];
const ALLOWED: &[&str] = &[
    "it", "fit", "xit", "pending", "beforeEach", "afterEach", "justBeforeEach", "aroundEach", "beforeSuite", "afterSuite", "itBehavesLike", "fitBehavesLike", "xitBehavesLike",
    "describe", "context", "fdescribe", "xdescribe", "fcontext", "xcontext", "sharedExamples",
];

/// The statements of a Quick group closure that call something outside an example or a hook. A file
/// that does not import Quick is left alone.
#[must_use]
pub fn quick_discouraged_call(root: &SyntaxNode) -> Vec<Span> {
    if !descendants(root, "import_declaration").into_iter().any(|import| has_token(import, "Quick")) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for call in descendants(root, "postfix_expression") {
        let Some(closure) = child(call, "trailing_closure").and_then(|t| child(t, "closure_expression")) else { continue };
        if callee(call).is_some_and(|name| GROUPS.contains(&name)) {
            statements(closure).into_iter().filter(|s| discouraged(s)).for_each(|s| found.push(s.span));
        }
    }
    found
}

/// The name of the function a call expression names, for a plain `name(...)` or `name { }`.
fn callee(call: &SyntaxNode) -> Option<&str> {
    let mut node = call;
    while node.kind == "postfix_expression" {
        node = node.children.first()?;
    }
    (node.kind == "primary_expression" && leaves(node).len() == 1).then(|| leaves(node).first().copied().and_then(token))?
}

fn statements(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for part in &node.children {
        match part.kind.as_str() {
            "statement" => found.push(part),
            "statements" | "statements_impl" => found.extend(statements(part)),
            _ => {}
        }
    }
    found
}

fn discouraged(statement: &SyntaxNode) -> bool {
    if has_token(statement, "TestState") {
        return false;
    }
    let declaration = child(statement, "declaration");
    let expression = child(statement, "expression");
    match (declaration, expression) {
        (Some(declaration), _) => matches!(declaration.children.first().map(|d| d.kind.as_str()), Some("variable_declaration" | "constant_declaration")) && has_call(declaration),
        (_, Some(expression)) => has_call(expression) && !callee_allowed(expression),
        _ => false,
    }
}

fn callee_allowed(expression: &SyntaxNode) -> bool {
    descendants(expression, "postfix_expression").first().is_some_and(|call| callee(call).is_some_and(|name| ALLOWED.contains(&name)))
}

fn has_call(node: &SyntaxNode) -> bool {
    descendants(node, "function_call_argument_clause").into_iter().next().is_some() || descendants(node, "trailing_closure").into_iter().next().is_some()
}
