//! The expression shapes the program-data analysis reads, as 0.12.x's `NodeProgramShapes` and
//! `NodeProgramObjects`: names, members, index reads, calls, and the entries of array and object
//! literals.

use super::super::shapes::{argument_values, is_parenthesized_list, parenthesized_values};
use super::super::syntax::first_identifier;
use super::Term;
use crate::domain::syntax::{first_of, parts, text};
use ward_analysis_api::domain::ir::SyntaxNode;
use super::super::{BINARY_PARTS, INDEXED_PARTS};

pub(super) const SINGLE: &str = "singleExpression";
pub(super) const PROPERTY: &str = "propertyAssignment";
pub(super) const MEMBER_OPERATORS: [&str; 2] = [".", "?."];
const NAME: &str = "propertyName";
const PLAIN_KEY: &str = "identifierOrKeyWord";

/// A member read: the object and the name after the dot.
pub(super) struct Member<'x> {
    pub(super) object: &'x SyntaxNode,
    pub(super) name: String,
}

/// A call: the callee and the argument nodes.
pub(super) struct Call<'x> {
    pub(super) callee: &'x SyntaxNode,
    pub(super) arguments: Vec<&'x SyntaxNode>,
}

/// The identifier token of an expression that is a bare name.
pub(super) fn name(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = parts(expression);
    if expression.kind != SINGLE || inner.len() != 1 || inner[0].kind != "identifierName" {
        return None;
    }
    first_identifier(inner[0])
}

/// The object and the name of `a.b` or `a?.b`.
pub(super) fn member(expression: &SyntaxNode) -> Option<Member<'_>> {
    let inner = parts(expression);
    if expression.kind != SINGLE || inner.len() != BINARY_PARTS || !MEMBER_OPERATORS.contains(&text(inner[1]).as_str()) {
        return None;
    }
    Some(Member {
        object: inner[0],
        name: text(inner[2]),
    })
}

/// The object of `a[i]`.
pub(super) fn indexed(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = parts(expression);
    (expression.kind == SINGLE && inner.len() == INDEXED_PARTS && text(inner[1]) == "[").then(|| inner[0])
}

/// The callee and the arguments of a call.
pub(super) fn call(expression: &SyntaxNode) -> Option<Call<'_>> {
    let inner = parts(expression);
    if expression.kind != SINGLE || inner.len() != 2 {
        return None;
    }
    let second = inner[1];
    if second.kind == "arguments" {
        return Some(Call {
            callee: inner[0],
            arguments: argument_values(second),
        });
    }
    (is_parenthesized_list(second) && text(inner[0]) != "(").then(|| Call {
        callee: inner[0],
        arguments: parenthesized_values(second),
    })
}

/// Whether an argument or an element spreads its value.
pub(super) fn is_spread(argument: &SyntaxNode) -> bool {
    parts(argument).first().is_some_and(|first| text(first) == "...")
}

/// The value expression of an argument node.
pub(super) fn value_of(argument: &SyntaxNode) -> &SyntaxNode {
    if argument.kind != "argument" {
        return argument;
    }
    parts(argument).last().copied().unwrap_or(argument)
}

/// The elements of an array literal, none when one spreads or is a hole.
pub(super) fn elements(literal: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    let mut found = Vec::new();
    for element in descendants(literal, "arrayElement") {
        if is_spread(element) {
            return None;
        }
        found.push(*parts(element).first()?);
    }
    Some(found)
}

/// The position of the token with `token` as its text.
pub(super) fn index_of_token(inner: &[&SyntaxNode], token: &str) -> Option<usize> {
    inner
        .iter()
        .position(|part| part.children.is_empty() && text(part) == token)
}

fn descendants<'x>(node: &'x SyntaxNode, kind: &str) -> Vec<&'x SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if child.kind == kind {
            found.push(child);
        } else if child.kind != "arrayLiteral" {
            found.extend(descendants(child, kind));
        }
    }
    found
}

fn object_literal<'x>(term: &Term<'x>) -> Option<&'x SyntaxNode> {
    let inner = parts(term.expression);
    (inner.len() == 1 && inner[0].kind == "objectLiteral").then(|| inner[0])
}

/// What an object literal holds under a key.
pub(super) enum Held<'x> {
    /// The value of the property.
    Value(&'x SyntaxNode),
    /// The literal has no such key.
    Absent,
}

/// The value of the property `name` of the object literal a term is; `None` when the term is no
/// literal or a key cannot be read.
pub(super) fn property<'x>(object: &Term<'x>, name: &str) -> Option<Held<'x>> {
    let literal = object_literal(object)?;
    let mut found = None;
    for child in &literal.children {
        if child.kind != PROPERTY {
            if child.children.is_empty() {
                continue;
            }
            return None;
        }
        if key(child)? == name {
            found = Some(child);
        }
    }
    Some(found.map_or(Held::Absent, |child| Held::Value(property_value(child))))
}

/// The values of the properties of the object literal a term is.
pub(super) fn values<'x>(object: &Term<'x>) -> Option<Vec<&'x SyntaxNode>> {
    let literal = object_literal(object)?;
    let mut found = Vec::new();
    for child in &literal.children {
        if child.kind == PROPERTY {
            key(child)?;
            found.push(property_value(child));
        } else if !child.children.is_empty() {
            return None;
        }
    }
    Some(found)
}

fn key(property: &SyntaxNode) -> Option<String> {
    let inner = parts(property);
    let first = first_name(&inner)?;
    let written = text(first);
    if first.kind == NAME && written.starts_with('[') {
        return None;
    }
    (first.kind == NAME || first.kind == PLAIN_KEY).then(|| unquoted(&written).to_owned())
}

fn first_name<'x>(inner: &[&'x SyntaxNode]) -> Option<&'x SyntaxNode> {
    let first = *inner.first()?;
    if first.kind == "generatorMethod" {
        return first_of(&parts(first), NAME);
    }
    (first.kind == NAME || first.kind == PLAIN_KEY).then_some(first)
}

fn unquoted(written: &str) -> &str {
    let bytes = written.as_bytes();
    let quoted = bytes.len() >= 2 && (bytes[0] == b'"' || bytes[0] == b'\'') && bytes[bytes.len() - 1] == bytes[0];
    if quoted { &written[1..written.len() - 1] } else { written }
}

fn property_value(property: &SyntaxNode) -> &SyntaxNode {
    let inner = parts(property);
    if inner.len() == BINARY_PARTS && text(inner[1]) == ":" { inner[2] } else { property }
}

/// Whether a term is an array, an object, a function or a property: a value with parts.
pub(super) fn structure(term: &Term<'_>) -> bool {
    let inner = parts(term.expression);
    term.expression.kind == PROPERTY
        || inner.len() == 1 && matches!(inner[0].kind.as_str(), "arrayLiteral" | "objectLiteral" | "anonymousFunction")
}
