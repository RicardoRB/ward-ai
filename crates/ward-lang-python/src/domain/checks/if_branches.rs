//! Checks of the branches of an `if` statement: an `else` after a branch that leaves, and arms that repeat.
use super::helpers::{is_token, of_kinds};
use super::statements::{words, body};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// The `elif` or `else` after a branch whose last statement is of kind `ender`.
fn else_after(root: &SyntaxNode, ender: &str) -> Vec<Hit> {
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .flat_map(|v| {
            let kids = &v.node.children;
            kids.iter()
                .enumerate()
                .filter(|(_, c)| c.kind == "block")
                .filter_map(|(at, block)| {
                    let next = kids.get(at + 1).filter(|n| is_token(n, "elif") || is_token(n, "else"))?;
                    (body(block).last()?.kind == ender).then(|| Hit::at(next.span))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// An `else` or `elif` after a branch that returns.
#[must_use]
pub fn superfluous_else_return(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    else_after(root, "return_stmt")
}

/// An `else` or `elif` after a branch that raises.
#[must_use]
pub fn superfluous_else_raise(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    else_after(root, "raise_stmt")
}

/// An `else` or `elif` after a branch that breaks.
#[must_use]
pub fn superfluous_else_break(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    else_after(root, "break_stmt")
}

/// An `else` or `elif` after a branch that continues.
#[must_use]
pub fn superfluous_else_continue(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    else_after(root, "continue_stmt")
}

/// An `elif` whose body is the same as the branch before it.
#[must_use]
pub fn if_with_same_arms(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .flat_map(|v| {
            let kids = &v.node.children;
            let blocks: Vec<usize> = (0..kids.len()).filter(|&at| kids[at].kind == "block").collect();
            blocks
                .windows(2)
                .filter_map(|pair| {
                    let keyword = kids[..pair[1]].iter().rfind(|c| is_token(c, "elif") || is_token(c, "else"))?;
                    let (before, after) = (words(&kids[pair[0]]), words(&kids[pair[1]]));
                    (is_token(keyword, "elif") && !before.is_empty() && before == after).then(|| Hit::at(keyword.span))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
