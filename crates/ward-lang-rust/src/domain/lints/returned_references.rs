//! A `&T` parameter of a small `Copy` type that the function hands back, as a reference or as its address: a copy
//! taken by value would end with the call.
use crate::domain::trees::{all, child, leaves, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The parameters of the file whose reference their function returns.
pub fn returned_references(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for function in all_functions(root) {
        collect(function, &mut found);
    }
    found
}

fn all_functions(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    functions(root, &mut found);
    found
}

fn functions<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == "function_" {
        found.push(node);
    }
    node.children.iter().for_each(|c| functions(c, found));
}

fn collect(function: &SyntaxNode, found: &mut Vec<Span>) {
    let Some(returned) = child(function, "functionReturnType").map(text) else { return };
    if !returned.contains('&') && !returned.contains('*') {
        return;
    }
    let (Some(parameters), Some(body)) = (child(function, "functionParameters"), child(function, "blockExpression"))
    else {
        return;
    };
    let mut values = Vec::new();
    tails(body, &mut values);
    returns(body, &mut values);
    for parameter in all(parameters, "functionParam") {
        let name = all(parameter, "identifierPattern").first().and_then(|p| child(p, "identifier")).map(text);
        if name.is_some_and(|name| values.iter().any(|value| hands_back(value, &name))) {
            found.push(parameter.span);
        }
    }
}

/// The `return` expressions at any depth of `node`.
fn returns<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.children.first().is_some_and(|c| c.kind == "'return'") {
        found.push(node);
    }
    node.children.iter().for_each(|c| returns(c, found));
}

/// What a body ends with: the last expression of a block, through the blocks in its place.
fn tails<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    let last = match node.kind.as_str() {
        "blockExpression" => child(node, "statements").and_then(|s| s.children.last()),
        "statement" | "expressionStatement" | "expression" | "expressionWithBlock" | "unsafeBlockExpression" => node
            .children
            .iter()
            .find(|c| {
                matches!(
                    c.kind.as_str(),
                    "expressionStatement" | "expressionWithBlock" | "unsafeBlockExpression" | "blockExpression"
                )
            }),
        _ => None,
    };
    match last {
        Some(inner) => tails(inner, found),
        None => found.push(node),
    }
}

/// Whether `value` names the parameter other than to read what it refers to.
fn hands_back(value: &SyntaxNode, name: &str) -> bool {
    let mut tokens = Vec::new();
    leaves(value, &mut tokens);
    tokens.iter().enumerate().any(|(at, token)| {
        text(token) == name && (at == 0 || text(tokens[at - 1]) != "*" || at > 1 && text(tokens[at - 2]) == "&")
    })
}
