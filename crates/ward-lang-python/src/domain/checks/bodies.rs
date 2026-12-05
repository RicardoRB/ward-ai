//! Reading the statements and names of a function body, without entering nested scopes.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// The kinds of the scopes whose bodies are separate.
pub const SCOPES: [&str; 2] = ["funcdef", "classdef"];
const ASSIGNMENTS: [&str; 2] = ["expr_stmt", "for_stmt"];
const TARGETS: [&str; 2] = ["testlist_star_expr", "exprlist"];

/// The descendants of `scope` of one of `kinds`, not entering `skip` kinds.
#[must_use]
pub fn own<'t>(scope: &'t SyntaxNode, kinds: &[&str], skip: &[&str]) -> Vec<&'t SyntaxNode> {
    let mut found = Vec::new();
    collect(scope, kinds, skip, &mut found);
    found
}

/// The descendants of `function` of one of `kinds`, not entering a nested function or class.
#[must_use]
pub fn own_scope<'t>(function: &'t SyntaxNode, kinds: &[&str]) -> Vec<&'t SyntaxNode> {
    own(function, kinds, &SCOPES)
}

fn collect<'t>(
    node: &'t SyntaxNode,
    kinds: &[&str],
    skip: &[&str],
    found: &mut Vec<&'t SyntaxNode>,
) {
    for child in &node.children {
        if kinds.contains(&child.kind.as_str()) {
            found.push(child);
        }
        if !skip.contains(&child.kind.as_str()) {
            collect(child, kinds, skip, found);
        }
    }
}

/// The names of the parameters of `function`, annotations dropped.
#[must_use]
pub fn parameter_names(function: &SyntaxNode) -> BTreeSet<String> {
    own_scope(function, &["tfpdef"])
        .into_iter()
        .map(|parameter| {
            let own = text(parameter);
            own.split(':').next().unwrap_or_default().to_owned()
        })
        .filter(|name| is_word(name))
        .collect()
}

/// The names assigned in the body of `function`, by `=` statements and `for` targets.
#[must_use]
pub fn assigned_names(function: &SyntaxNode) -> BTreeSet<String> {
    own_scope(function, &ASSIGNMENTS)
        .into_iter()
        .flat_map(|statement| names(&target(statement)))
        .collect()
}

/// The plain names in a comma-separated target list, brackets and stars dropped.
#[must_use]
pub fn names(targets: &str) -> Vec<String> {
    targets
        .split(',')
        .map(|piece| {
            piece
                .trim_start_matches(['*', '(', '['])
                .trim_end_matches([')', ']'])
        })
        .filter(|bare| is_identifier(bare))
        .map(str::to_owned)
        .collect()
}

/// The first direct child of `kind`.
#[must_use]
pub fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

fn target(statement: &SyntaxNode) -> String {
    statement
        .children
        .iter()
        .find(|child| TARGETS.contains(&child.kind.as_str()))
        .map(text)
        .unwrap_or_default()
}

fn is_word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_identifier(text: &str) -> bool {
    is_word(text) && !text.starts_with(|c: char| c.is_ascii_digit())
}
