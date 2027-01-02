//! A string that is not the format string of a macro and names, in braces, values that are in scope: a `format!`
//! that was forgotten.
use super::Found;
use super::operands::called;
use super::format_placeholders::{Placeholder, placeholders};
use crate::domain::scopes::scopes_of;
use crate::domain::trees::{child, leaves, text};
use std::cell::OnceCell;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingFlag, BindingKind, ScopeKind, UnitScopes};

/// Nodes whose strings are read by a macro or by the compiler.
const EXEMPT: [&str; 5] = ["macroInvocation", "macroInvocationSemi", "macroRulesDefinition", "outerAttribute", "innerAttribute"];

/// Methods of text that look for their argument in another text; `split*` and `trim*matches` are added by shape.
const SEARCHES: [&str; 11] = [
    "replace", "replacen", "find", "rfind", "contains", "starts_with", "ends_with", "strip_prefix", "strip_suffix",
    "matches", "match_indices",
];

/// A string literal with placeholders, with the nodes around it, outermost first.
struct Candidate<'a> {
    literal: &'a SyntaxNode,
    placeholders: Vec<Placeholder>,
    ancestors: Vec<&'a SyntaxNode>,
}

/// A string outside a macro that names values in scope in braces.
pub(crate) fn literal_string_with_formatting_args(root: &SyntaxNode) -> Vec<Found> {
    let mut candidates = Vec::new();
    collect(root, &mut Vec::new(), &mut candidates);
    let scopes = OnceCell::new();
    candidates
        .iter()
        .filter(|candidate| !searched_for(candidate))
        .filter(|candidate| all_in_scope(scopes.get_or_init(|| scopes_of(root)), candidate))
        .filter(|candidate| !filled_by_code(root, candidate))
        .map(|candidate| Found::unsure(candidate.literal.span))
        .collect()
}

fn collect<'a>(node: &'a SyntaxNode, ancestors: &mut Vec<&'a SyntaxNode>, found: &mut Vec<Candidate<'a>>) {
    if EXEMPT.contains(&node.kind.as_str()) {
        return;
    }
    if let Some(placeholders) = literal_source(node).and_then(|source| placeholders(&source))
        && !placeholders.is_empty()
    {
        found.push(Candidate { literal: node, placeholders, ancestors: ancestors.clone() });
    }
    ancestors.push(node);
    node.children.iter().for_each(|c| collect(c, ancestors, found));
    ancestors.pop();
}

/// The text of a string or raw string literal, as written.
fn literal_source(node: &SyntaxNode) -> Option<String> {
    let [leaf] = node.children.as_slice() else { return None };
    let string = node.kind == "literalExpression" && matches!(leaf.kind.as_str(), "STRING_LITERAL" | "RAW_STRING_LITERAL");
    string.then(|| text(leaf))
}

/// Whether every name of every placeholder is a parameter or a local that the literal can see.
fn all_in_scope(scopes: &UnitScopes, candidate: &Candidate<'_>) -> bool {
    let visible = locals_at(scopes, candidate.literal.span.start_offset());
    candidate.placeholders.iter().flat_map(|p| &p.names).all(|name| visible.iter().any(|local| local == name))
}

/// The parameters and locals that are visible at `offset`, up to the function that holds it.
fn locals_at(scopes: &UnitScopes, offset: usize) -> Vec<&str> {
    let depth = |scope: &ward_analysis_api::domain::scope::Scope| std::iter::successors(Some(scope), |s| scopes.parent(s)).count();
    let holds = scopes.scopes().iter().filter(|s| s.span.start_offset() <= offset && offset < s.span.end_offset());
    let mut current = holds.max_by_key(|s| depth(s));
    let mut names = Vec::new();
    while let Some(scope) = current {
        let locals = scope.bindings.iter().filter(|b| {
            matches!(b.kind, BindingKind::Parameter | BindingKind::Variable | BindingKind::Constant)
                && !b.flags.contains(&BindingFlag::Hoisted)
                && b.declaration.start_offset() < offset
        });
        names.extend(locals.map(|b| b.name.as_str()));
        current = scopes.parent(scope).filter(|_| scope.kind != ScopeKind::Function);
    }
    names
}

fn searches(name: &str) -> bool {
    let trims = name.starts_with("trim") && name.ends_with("matches");
    SEARCHES.contains(&name) || name.starts_with("split") || name.starts_with("rsplit") || trims
}

/// Whether the literal is an argument of a method that looks for it.
fn searched_for(candidate: &Candidate<'_>) -> bool {
    let mut outward = candidate.ancestors.iter().rev().skip_while(|a| a.kind == "expression");
    let params = outward.next().is_some_and(|a| a.kind == "callParams");
    params && outward.next().and_then(|call| called(call)).is_some_and(|name| searches(&name))
}

/// Whether the code replaces the placeholders itself: `replace` is called on the literal or on the local that holds
/// it, or the same function writes one placeholder as a text of its own.
fn filled_by_code(root: &SyntaxNode, candidate: &Candidate<'_>) -> bool {
    let body = candidate.ancestors.iter().rev().find(|a| a.kind == "function_").copied().unwrap_or(root);
    replaced_directly(candidate)
        || bound_local(candidate).is_some_and(|local| replaces_on(body, &local))
        || writes_a_placeholder(body, candidate)
}

/// Whether the literal is the receiver, through method calls, of a `replace`.
fn replaced_directly(candidate: &Candidate<'_>) -> bool {
    let mut inner = candidate.literal;
    for outer in candidate.ancestors.iter().rev() {
        let receiver = outer.children.first().is_some_and(|first| std::ptr::eq(first, inner));
        let wraps = outer.children.len() == 1;
        if !receiver && !wraps {
            return false;
        }
        if called(outer).is_some_and(|name| name == "replace" || name == "replacen") {
            return true;
        }
        inner = outer;
    }
    false
}

/// The name of the `let` whose value holds the literal.
fn bound_local(candidate: &Candidate<'_>) -> Option<String> {
    let statement = candidate.ancestors.iter().rev().take_while(|a| a.kind != "function_").find(|a| a.kind == "letStatement")?;
    let mut all = Vec::new();
    leaves(child(statement, "patternNoTopAlt")?, &mut all);
    all.iter().find(|l| l.kind == "NON_KEYWORD_IDENTIFIER").map(|l| text(l))
}

/// Whether something below `node` calls `replace` on a chain that starts at the name `local`.
fn replaces_on(node: &SyntaxNode, local: &str) -> bool {
    let replace = called(node).is_some_and(|name| name == "replace" || name == "replacen");
    let on_local = || {
        let mut all = Vec::new();
        leaves(node, &mut all);
        all.iter().find(|l| l.kind == "NON_KEYWORD_IDENTIFIER").is_some_and(|l| text(l) == local)
    };
    (replace && on_local()) || node.children.iter().any(|c| replaces_on(c, local))
}

/// The text between the quotes of a string literal.
fn content(node: &SyntaxNode) -> Option<String> {
    let source = literal_source(node)?;
    Some(source[source.find('"')? + 1..source.rfind('"')?].to_owned())
}

/// Whether another literal below `node` is exactly one of the placeholders, or holds the literal that is nothing but a
/// placeholder: the two are a template and the key that the code fills it with.
fn writes_a_placeholder(node: &SyntaxNode, candidate: &Candidate<'_>) -> bool {
    let pairs = || {
        let other = content(node).filter(|_| !std::ptr::eq(node, candidate.literal))?;
        let own = content(candidate.literal)?;
        Some(candidate.placeholders.iter().any(|p| p.text == other || (p.text == own && other.contains(&own))))
    };
    pairs() == Some(true) || node.children.iter().any(|c| writes_a_placeholder(c, candidate))
}
