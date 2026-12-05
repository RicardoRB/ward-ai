//! Questions about statements that the control-flow lowering asks.

use super::super::syntax::{children, is_identifier, text, tokens};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The first child of kind `kind`.
#[must_use]
pub fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    children(node, kind).into_iter().next()
}

/// Whether a direct child is the token `word`.
#[must_use]
pub fn has_token(node: &SyntaxNode, word: &str) -> bool {
    node.children
        .iter()
        .any(|child| child.children.is_empty() && text(child) == word)
}

/// Whether the node holds a call or an `await`, so that running it may raise.
#[must_use]
pub fn may_throw(node: &SyntaxNode) -> bool {
    if node.children.is_empty() {
        let word = text(node);
        return word == "(" || word == "await";
    }
    node.children.iter().any(may_throw)
}

fn only_text(node: &SyntaxNode) -> String {
    let all = tokens(node);
    if all.len() == 1 {
        text(all[0]).to_owned()
    } else {
        String::new()
    }
}

/// Whether the condition is the constant `True` or `1`.
#[must_use]
pub fn is_always_true(condition: &SyntaxNode) -> bool {
    let word = only_text(condition);
    word == "True" || word == "1"
}

/// Whether a `case` block matches everything: a bare name with no guard.
#[must_use]
pub fn is_catch_all(case_block: &SyntaxNode) -> bool {
    if !children(case_block, "guard").is_empty() {
        return false;
    }
    let Some(patterns) = child(case_block, "patterns") else {
        return false;
    };
    let all = tokens(patterns);
    if all.len() != 1 {
        return false;
    }
    let word = text(all[0]);
    is_identifier(word) && !matches!(word, "None" | "True" | "False")
}

/// Whether a loop over the iterable runs at least once.
#[must_use]
pub fn always_runs(iterable: &SyntaxNode) -> bool {
    let all = tokens(iterable);
    let Some(first) = all.first().map(|token| text(token)) else {
        return false;
    };
    if first == "range" {
        return all.len() > 1 && text(all[1]) == "(";
    }
    if matches!(first, "[" | "{" | "(") {
        return all.len() > 2 && !is_comprehension(&all) && has_display_element(&all, first);
    }
    false
}

fn is_comprehension(all: &[&SyntaxNode]) -> bool {
    all.iter().any(|token| text(token) == "for")
}

fn has_display_element(all: &[&SyntaxNode], open: &str) -> bool {
    open != "(" || all.iter().any(|token| text(token) == ",")
}
