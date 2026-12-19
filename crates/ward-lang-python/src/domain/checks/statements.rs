//! Readers of the statements of a Python block: the words of a node and the statements directly in a block.
use super::helpers::is_token;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaves, text};

pub(super) fn words(node: &SyntaxNode) -> Vec<String> {
    leaves(node)
        .into_iter()
        .filter(|l| !matches!(l.kind.as_str(), "NEWLINE" | "INDENT" | "DEDENT"))
        .map(text)
        .collect()
}

fn peel(mut node: &SyntaxNode) -> &SyntaxNode {
    while matches!(node.kind.as_str(), "stmt" | "compound_stmt" | "simple_stmt" | "flow_stmt")
        && node.children.len() == 1
    {
        node = &node.children[0];
    }
    node
}

fn flatten<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t SyntaxNode>) {
    match node.kind.as_str() {
        "simple_stmts" => out.extend(node.children.iter().filter(|c| c.kind == "simple_stmt").map(peel)),
        "stmt" if node.children.len() == 1 && node.children[0].kind == "simple_stmts" => flatten(&node.children[0], out),
        _ => out.push(peel(node)),
    }
}

/// The statements directly in `block`, each peeled to its own node (`return_stmt`, `if_stmt`, ...).
pub(super) fn body(block: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    for child in block.children.iter().filter(|c| matches!(c.kind.as_str(), "stmt" | "simple_stmts")) {
        flatten(child, &mut out);
    }
    out
}

pub(super) fn block_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    node.children.iter().find(|c| c.kind == "block")
}

pub(super) fn has_token(node: &SyntaxNode, word: &str) -> bool {
    node.children.iter().any(|c| is_token(c, word))
}
