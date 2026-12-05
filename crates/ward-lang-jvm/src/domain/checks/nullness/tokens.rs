//! Reads how a local variable of known nullness is used in a run of tokens.
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves};

/// How one occurrence of the variable is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Use {
    /// Compared with `null`.
    NullComparison,
    /// The receiver of a member access.
    Receiver,
    /// Returned from the method.
    Returned,
    /// Read as a value, for instance passed on.
    Load,
}

/// One occurrence of the variable and how it is used.
pub(super) struct Occurrence<'a> {
    pub token: &'a SyntaxNode,
    pub usage: Use,
}

/// The leaf tokens of `nodes`, in order.
pub(super) fn tokens<'a>(nodes: &[&'a SyntaxNode]) -> Vec<&'a SyntaxNode> {
    nodes.iter().flat_map(|node| leaves(node)).collect()
}

/// Whether the tokens assign `name` anywhere.
pub(super) fn assigns(tokens: &[&SyntaxNode], name: &str) -> bool {
    (0..tokens.len()).any(|index| {
        is_name(tokens, index, name) && is_assignment(text_at(tokens, index as isize + 1))
    })
}

/// Every occurrence of `name` that is not a member of another object.
pub(super) fn uses<'a>(tokens: &[&'a SyntaxNode], name: &str) -> Vec<Occurrence<'a>> {
    (0..tokens.len())
        .filter(|&index| is_name(tokens, index, name))
        .map(|index| Occurrence {
            token: tokens[index],
            usage: classify(tokens, index),
        })
        .collect()
}

fn classify(tokens: &[&SyntaxNode], index: usize) -> Use {
    let at = index as isize;
    let next = text_at(tokens, at + 1);
    let before = text_at(tokens, at - 1);
    if next == "." {
        return Use::Receiver;
    }
    let after = is_equality(next) && text_at(tokens, at + 2) == "null";
    let ahead = is_equality(before) && index >= 2 && text_at(tokens, at - 2) == "null";
    if after || ahead {
        Use::NullComparison
    } else if before == "return" {
        Use::Returned
    } else {
        Use::Load
    }
}

fn is_name(tokens: &[&SyntaxNode], index: usize, name: &str) -> bool {
    text_at(tokens, index as isize) == name && (index == 0 || text_at(tokens, index as isize - 1) != ".")
}

fn is_equality(token: &str) -> bool {
    token == "==" || token == "!="
}

fn is_assignment(token: &str) -> bool {
    token.ends_with('=') && !is_equality(token) && token != "<=" && token != ">="
}

fn text_at<'a>(tokens: &[&'a SyntaxNode], index: isize) -> &'a str {
    usize::try_from(index)
        .ok()
        .and_then(|at| tokens.get(at))
        .map_or("", |leaf| leaf_text(leaf))
}
