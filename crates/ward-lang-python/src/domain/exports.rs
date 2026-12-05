//! The names a file lists in a literal `__all__`.

use super::syntax::{children, dotted_name, is_identifier, text, tokens};
use ward_analysis_api::domain::ir::{Symbol, SyntaxNode};

const VALUE_INDEX: usize = 2;
const MIN_LIST_TOKENS: usize = 2;
const ASSIGNMENT_PARTS: usize = 2;
const MIN_STRING_LENGTH: usize = 2;

/// The names of the first top-level `__all__ = [...]` made only of plain strings.
#[must_use]
pub fn declared_all(tree: &SyntaxNode) -> Option<Vec<String>> {
    top_level_statements(tree).into_iter().find_map(literal_all)
}

/// The exports of the module `tree`; a literal `__all__` replaces them.
#[must_use]
pub fn exported(tree: &SyntaxNode) -> Vec<Symbol> {
    let mut names = Vec::new();
    let mut all = Vec::new();
    let mut literal = false;
    for statement in top_level_statements(tree) {
        names.extend(definition(statement));
        if let Some(listed) = literal_all(statement) {
            literal = true;
            all.extend(listed.into_iter().map(|name| symbol(name, statement)));
        }
    }
    if literal { all } else { names }
}

fn symbol(name: String, statement: &SyntaxNode) -> Symbol {
    Symbol {
        name,
        span: statement.span,
        kind: String::new(),
        detail: String::new(),
    }
}

/// The names a top-level statement defines: a function, a class or an assignment target.
fn definition(statement: &SyntaxNode) -> Vec<Symbol> {
    match statement.kind.as_str() {
        "decorated" => statement.children.iter().flat_map(definition).collect(),
        "funcdef" | "classdef" => children(statement, "name")
            .into_iter()
            .take(1)
            .map(|name| symbol(dotted_name(name), statement))
            .collect(),
        "expr_stmt" => assigned_name(statement).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The target of `name = value` or `name: type = value`; augmented ones define none.
fn assigned_name(statement: &SyntaxNode) -> Option<Symbol> {
    let parts = &statement.children;
    if parts.len() < ASSIGNMENT_PARTS {
        return None;
    }
    let target = dotted_name(&parts[0]);
    let assigns = text(&parts[1]) == "=" || parts[1].kind == "annassign";
    (assigns && is_identifier(&target)).then(|| symbol(target, statement))
}

/// The statements at the top of the file: compound statements and the parts of simple lines.
#[must_use]
pub fn top_level_statements(tree: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut statements = Vec::new();
    for stmt in children(tree, "stmt") {
        for part in &stmt.children {
            if part.kind == "compound_stmt" {
                statements.extend(part.children.iter());
            } else {
                for simple in children(part, "simple_stmt") {
                    statements.extend(simple.children.iter());
                }
            }
        }
    }
    statements
}

fn literal_all(statement: &SyntaxNode) -> Option<Vec<String>> {
    let parts = &statement.children;
    if statement.kind != "expr_stmt" || parts.len() <= VALUE_INDEX {
        return None;
    }
    if dotted_name(&parts[0]) != "__all__" || text(&parts[1]) != "=" {
        return None;
    }
    let listed: Vec<&SyntaxNode> = parts[VALUE_INDEX..].iter().flat_map(tokens).collect();
    literal_items(&listed)
}

fn literal_items(listed: &[&SyntaxNode]) -> Option<Vec<String>> {
    let (first, last) = (listed.first()?, listed.last()?);
    if listed.len() < MIN_LIST_TOKENS || text(first) != "[" || text(last) != "]" {
        return None;
    }
    let mut items = Vec::new();
    for token in &listed[1..listed.len() - 1] {
        let word = text(token);
        if word == "," {
            continue;
        }
        items.push(plain_string(word)?);
    }
    Some(items)
}

fn plain_string(word: &str) -> Option<String> {
    let characters: Vec<char> = word.chars().collect();
    let quote = *characters.first()?;
    let plain = characters.len() >= MIN_STRING_LENGTH
        && (quote == '\'' || quote == '"')
        && characters.last() == Some(&quote);
    plain.then(|| characters[1..characters.len() - 1].iter().collect())
}
