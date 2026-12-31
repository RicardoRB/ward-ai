//! A `&T` parameter of a small `Copy` type that the function hands back, as a reference or as its address, or that a
//! lifetime ties to the result: a copy taken by value would end with the call.
use super::values::tails;
use crate::domain::trees::{all, child, children, leaves, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The calls that keep the reference they are handed in their result.
const WRAPPING_CALLS: [&str; 7] = ["Some", "Ok", "Err", "from_ref", "ptr::from_ref", "std::ptr::from_ref", "core::ptr::from_ref"];

/// The parameters of the file whose reference their function returns.
pub fn returned_references(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    functions(root, &mut found);
    found
}

fn functions(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "function_" {
        collect(node, found);
    }
    node.children.iter().for_each(|c| functions(c, found));
}

fn collect(function: &SyntaxNode, found: &mut Vec<Span>) {
    let Some(returned) = child(function, "functionReturnType") else { return };
    let (Some(parameters), Some(body)) = (child(function, "functionParameters"), child(function, "blockExpression"))
    else {
        return;
    };
    let mut values = Vec::new();
    tails(body, &mut values);
    returns(body, &mut values);
    let lifetimes = lifetimes(returned);
    let has_receiver = child(parameters, "selfParam").is_some();
    for parameter in all(parameters, "functionParam") {
        let tied = self::lifetimes(parameter).iter().any(|one| lifetimes.contains(one))
            || !has_receiver && lifetimes.contains("'_");
        let name = all(parameter, "identifierPattern").first().and_then(|p| child(p, "identifier")).map(text);
        let Some(name) = name else { continue };
        let names = aliases(body, name);
        if tied || values.iter().any(|value| hands_back(value, &names)) {
            found.push(parameter.span);
        }
    }
}

/// The lifetimes written below `node`.
fn lifetimes(node: &SyntaxNode) -> BTreeSet<String> {
    let mut tokens = Vec::new();
    leaves(node, &mut tokens);
    tokens.into_iter().map(text).filter(|token| token.len() > 1 && token.starts_with('\'') && !token.ends_with('\'')).collect()
}

/// The parameter and the names that a `let` gives it as it is.
fn aliases(body: &SyntaxNode, name: String) -> BTreeSet<String> {
    let mut names = BTreeSet::from([name]);
    let mut lets = Vec::new();
    every(body, "letStatement", &mut lets);
    for one in lets {
        let bound = child(one, "patternNoTopAlt").map(text);
        let value = child(one, "expression");
        if let (Some(bound), Some(value)) = (bound, value)
            && hands_back(value, &names)
        {
            names.insert(bound);
        }
    }
    names
}

fn every<'a>(node: &'a SyntaxNode, kind: &str, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        found.push(node);
    }
    node.children.iter().for_each(|c| every(c, kind, found));
}

/// The `return` expressions at any depth of `node`.
fn returns<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.children.first().is_some_and(|c| c.kind == "'return'") {
        found.push(node);
    }
    node.children.iter().for_each(|c| returns(c, found));
}

/// Whether `value` is the reference itself, alone or held by what is built of it. A reference passed on as an
/// argument, a receiver or an index is only read.
fn hands_back(value: &SyntaxNode, names: &BTreeSet<String>) -> bool {
    let first = value.children.first().map(|c| c.kind.as_str());
    match (value.kind.as_str(), first) {
        ("pathExpression", _) => names.contains(&text(value)),
        (_, Some("'&'")) => value.children.last().is_some_and(|inner| reborrows(inner, names)),
        (_, Some("'return'" | "'('")) => value.children.iter().any(|c| hands_back(c, names)),
        _ if child(value, "'as'").is_some() => {
            let pointer = child(value, "typeNoBounds").map(text).is_some_and(|t| t.starts_with(['*', '&']));
            pointer && value.children.first().is_some_and(|inner| hands_back(inner, names))
        }
        ("expression", _) if child(value, "'('").is_some() => is_wrapping_call(value, names),
        ("structExprField", _) if child(value, "expression").is_none() => names.contains(&text(value)),
        ("structExprField", _) => children(value, "expression").any(|c| hands_back(c, names)),
        ("expression" | "statement" | "expressionStatement", _) => {
            value.children.len() == 1 && value.children.iter().any(|c| hands_back(c, names))
        }
        ("structExpression" | "structExprStruct" | "structExprTuple" | "structExprFields" | "tupleElements"
            | "arrayExpression" | "arrayElements", _) => value.children.iter().any(|c| hands_back(c, names)),
        _ => false,
    }
}

/// What follows a `&`: the name, or `*name`.
fn reborrows(inner: &SyntaxNode, names: &BTreeSet<String>) -> bool {
    match inner.children.first().map(|c| c.kind.as_str()) {
        Some("'*'") => inner.children.last().is_some_and(|target| hands_back(target, names)),
        _ => hands_back(inner, names),
    }
}

fn is_wrapping_call(call: &SyntaxNode, names: &BTreeSet<String>) -> bool {
    let callee = call.children.first().map(text).unwrap_or_default();
    WRAPPING_CALLS.contains(&callee.as_str())
        && child(call, "callParams").is_some_and(|args| args.children.iter().any(|a| hands_back(a, names)))
}
