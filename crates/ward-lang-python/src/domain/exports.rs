//! The names a file lists in a literal `__all__`.

use super::syntax::{children, dotted_name, text, tokens};
use ward_analysis_api::domain::ir::SyntaxNode;

const VALUE_INDEX: usize = 2;
const MIN_LIST_TOKENS: usize = 2;
const MIN_STRING_LENGTH: usize = 2;

/// The names of the first top-level `__all__ = [...]` made only of plain strings.
#[must_use]
pub fn declared_all(tree: &SyntaxNode) -> Option<Vec<String>> {
    top_level_statements(tree).into_iter().find_map(literal_all)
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
