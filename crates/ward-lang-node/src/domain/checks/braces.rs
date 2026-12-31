//! The checks of where braces and decorators stand: the opening brace of a block on a line of its
//! own, `else`, `catch` and `finally` below the closing brace, and a decorator on or off the line
//! of the declaration it decorates.

use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, leaves, visits};

/// The nodes whose `{` opens a block of statements, a class body or a list of members.
const BLOCK_OWNERS: [&str; 16] = [
    "caseBlock",
    "namespaceDeclaration",
    "arrowFunctionBody",
    "anonymousFunction",
    "block",
    "classTail",
    "functionDeclaration",
    "propertyMemberDeclaration",
    "constructorDeclaration",
    "methodDefinition",
    "getAccessor",
    "setAccessor",
    "objectType",
    "enumDeclaration",
    "interfaceDeclaration",
    "functionBody",
];

/// The index of each token by the start of its source text.
fn index_of(tokens: &[&SyntaxNode]) -> BTreeMap<usize, usize> {
    tokens
        .iter()
        .enumerate()
        .map(|(position, token)| (token.span.start_offset(), position))
        .collect()
}

/// Whether the brace opens an object type that is no interface body, such as a type argument or a
/// member type: it is a type, not a block.
fn is_type_literal_in_a_type(visit: &Visit<'_>) -> bool {
    visit.parent().is_some_and(|parent| parent.kind == "objectType")
        && visit.ancestors.iter().rev().nth(1).is_none_or(|owner| owner.kind != "interfaceDeclaration")
}

/// Each opening brace of a block that stands on a line after the token before it.
#[must_use]
pub fn left_curly(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    let tokens = leaves(root);
    let index = index_of(&tokens);
    visits(root, &|kind| kind == "'{'")
        .into_iter()
        .filter(|visit| visit.parent().is_some_and(|parent| BLOCK_OWNERS.contains(&parent.kind.as_str())))
        .filter(|visit| !is_type_literal_in_a_type(visit))
        .filter(|visit| !is_standalone_block(visit))
        .filter(|visit| {
            let position = index[&visit.node.span.start_offset()];
            position > 0 && tokens[position - 1].span.end_line() < visit.node.span.start_line()
        })
        .map(|visit| visit.node.span)
        .collect()
}

/// A block that is a statement of its own: no owner token comes before its brace, so the brace
/// has nothing to hang on.
fn is_standalone_block(visit: &Visit<'_>) -> bool {
    if visit.parent().is_none_or(|parent| parent.kind != "block") {
        return false;
    }
    let mut owners = visit.ancestors.iter().rev().skip(1);
    let first = owners.next().map(|node| node.kind.as_str());
    let holder = if first == Some("statement") { owners.next().map(|node| node.kind.as_str()) } else { first };
    matches!(holder, Some("sourceElement" | "statementList"))
}

/// Each `else`, `catch` and `finally` that starts a line after the closing brace it follows; a
/// method named `catch` is none of them.
#[must_use]
pub fn right_curly(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    let tokens = leaves(root);
    let names: Vec<usize> = visits(root, &|kind| kind == "'catch'")
        .into_iter()
        .filter(|visit| visit.parent().is_some_and(|parent| parent.kind != "catchProduction"))
        .map(|visit| visit.node.span.start_offset())
        .collect();
    tokens
        .windows(2)
        .filter(|pair| matches!(pair[1].kind.as_str(), "'else'" | "'catch'" | "'finally'"))
        .filter(|pair| !names.contains(&pair[1].span.start_offset()))
        .filter(|pair| pair[0].kind == "'}'" && pair[0].span.end_line() < pair[1].span.start_line())
        .map(|pair| pair[1].span)
        .collect()
}

/// The decorators of the lists that sit on a class or on a class member, each with the token that
/// follows it.
fn decorators_before_declarations<'t>(
    root: &'t SyntaxNode,
    tokens: &[&'t SyntaxNode],
) -> Vec<(&'t SyntaxNode, &'t SyntaxNode)> {
    let index = index_of(tokens);
    visits(root, &|kind| kind == "decorator")
        .into_iter()
        .filter(|visit| {
            visit
                .parent()
                .is_some_and(|list| list.kind == "decoratorList")
                && visit
                .ancestors
                .iter()
                .rev()
                .nth(1)
                .is_some_and(|owner| matches!(owner.kind.as_str(), "classElement" | "classDeclaration" | "exportStatement"))
        })
        .filter_map(|visit| {
            let last = leaves(visit.node).last().copied()?;
            let next = tokens.get(index.get(&last.span.start_offset())? + 1)?;
            Some((visit.node, *next))
        })
        .collect()
}

/// Each decorator that stands on the line of the token after it, which is a decorator or the
/// declaration.
#[must_use]
pub fn decorator_shares_line(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    let tokens = leaves(root);
    // one decorator without arguments may share the line of what it decorates
    let alone: Vec<Span> = visits(root, &|kind| kind == "decoratorList")
        .into_iter()
        .filter_map(|list| match list.node.children.as_slice() {
            [only] if !takes_arguments(only) => Some(only.span),
            _ => None,
        })
        .collect();
    decorators_before_declarations(root, &tokens)
        .into_iter()
        .filter(|(decorator, _)| !alone.contains(&decorator.span))
        .filter(|(decorator, next)| decorator.span.end_line() == next.span.start_line())
        .map(|(decorator, _)| decorator.span)
        .collect()
}

/// Whether something stands between the parentheses of a decorator.
fn takes_arguments(decorator: &SyntaxNode) -> bool {
    let tokens = leaves(decorator);
    tokens
        .iter()
        .position(|token| token.kind == "'('")
        .is_some_and(|open| tokens.get(open + 1).is_some_and(|next| next.kind != "')'"))
}

/// Each decorator that ends on a line before the token after it.
#[must_use]
pub fn decorator_alone_on_line(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    let tokens = leaves(root);
    decorators_before_declarations(root, &tokens)
        .into_iter()
        .filter(|(decorator, next)| decorator.span.end_line() < next.span.start_line())
        .map(|(decorator, _)| decorator.span)
        .collect()
}
