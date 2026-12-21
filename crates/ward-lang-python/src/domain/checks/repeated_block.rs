//! Four or more `if` statements of one block in a function that have the same shape.
//!
//! The shape is every node kind of the statement down to the leaves. Identifiers and keywords must
//! be the same; string and number literals may differ. An `if` with an `elif` or `else` is not read,
//! and neither is one whose body is only a `pass`, `continue`, `break` or `return`: a run of those
//! is a dispatch on values, not a block pasted again.
use super::helpers::of_kinds;
use super::statements::{block_of, body, words};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

/// The fewest statements of one shape in a block that are reported.
const REPEATS: usize = 4;
/// The children of an `if` with no `elif` or `else`: the keyword, the test, the colon and the block.
const PLAIN_IF_PARTS: usize = 4;

fn is_literal(kind: &str) -> bool {
    kind.contains("STRING") || kind.contains("NUMBER")
}

fn shape(node: &SyntaxNode, out: &mut String) {
    out.push('(');
    out.push_str(&node.kind);
    if node.children.is_empty() {
        let layout = matches!(node.kind.as_str(), "NEWLINE" | "INDENT" | "DEDENT");
        if !layout && !is_literal(&node.kind) {
            out.push(' ');
            out.push_str(&text(node));
        }
    }
    for child in &node.children {
        shape(child, out);
    }
    out.push(')');
}

fn only_leaves_or_passes(block: &SyntaxNode) -> bool {
    let statements = body(block);
    matches!(statements.as_slice(), [only] if matches!(
        only.kind.as_str(),
        "pass_stmt" | "continue_stmt" | "break_stmt" | "return_stmt"
    ))
}

fn plain_if(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    if statement.kind != "if_stmt" || statement.children.len() != PLAIN_IF_PARTS {
        return None;
    }
    block_of(statement).filter(|block| !only_leaves_or_passes(block) && !words(block).is_empty())
}

fn copies(block: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut groups: Vec<(String, Vec<&SyntaxNode>)> = Vec::new();
    for statement in body(block) {
        if plain_if(statement).is_none() {
            continue;
        }
        let mut signature = String::new();
        shape(statement, &mut signature);
        match groups.iter_mut().find(|(known, _)| *known == signature) {
            Some((_, same)) => same.push(statement),
            None => groups.push((signature, vec![statement])),
        }
    }
    groups
        .into_iter()
        .filter(|(_, same)| same.len() >= REPEATS)
        .flat_map(|(_, same)| same.into_iter().skip(1))
        .collect()
}

/// The second and later copies of an `if` that four or more statements of a block repeat.
#[must_use]
pub fn repeated_block(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["block"])
        .into_iter()
        .filter(|visit| visit.ancestors.iter().any(|a| a.kind == "funcdef"))
        .flat_map(|visit| copies(visit.node).into_iter().map(|c| Hit::at(c.span)).collect::<Vec<_>>())
        .collect()
}
