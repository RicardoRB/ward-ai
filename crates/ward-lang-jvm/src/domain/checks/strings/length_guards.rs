//! Reads a comparison of a length with an index, such as `value.length() < cut`, and says which
//! receiver and index it relates and in which branch the length is below the index.
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaves, text};

const LENGTH_CALL: &str = ".length()";
const IDENTIFIER: &str = "IDENTIFIER";
const COMPARISON_PARTS: usize = 3;
const OPERATORS: [&str; 4] = ["<", "<=", ">", ">="];
const STEPS: [&str; 2] = ["++", "--"];
const ASSIGNMENTS: [&str; 12] = [
    "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>=",
];

/// A length that is below an index in one branch of a test.
pub(super) struct Bound {
    /// The text of the receiver whose length is compared.
    pub receiver: String,
    /// The text of the index.
    pub index: String,
    /// Whether the length is strictly below the index, not only at most the index.
    pub strict: bool,
    /// Whether the length is below the index when the test is true, not when it is false.
    pub in_then: bool,
}

/// Reads `comparison`, a `length OP index` or `index OP length` test.
pub(super) fn bound(comparison: &SyntaxNode, method: &SyntaxNode) -> Option<Bound> {
    let parts = &comparison.children;
    let operator = if parts.len() == COMPARISON_PARTS {
        text(&parts[1])
    } else {
        String::new()
    };
    if !OPERATORS.contains(&operator.as_str()) {
        return None;
    }
    if let Some(left) = receiver(&parts[0], method) {
        return Some(of(left, &parts[2], &operator));
    }
    receiver(&parts[2], method).map(|found| of(found, &parts[0], flipped(&operator)))
}

fn of(receiver: String, index: &SyntaxNode, operator: &str) -> Bound {
    Bound {
        receiver,
        index: text(index),
        strict: operator == "<" || operator == ">=",
        in_then: operator == "<" || operator == "<=",
    }
}

fn flipped(operator: &str) -> &'static str {
    match operator {
        "<" => ">",
        "<=" => ">=",
        ">" => "<",
        _ => "<=",
    }
}

/// The receiver of a `receiver.length()` call or of a local that holds one.
fn receiver(side: &SyntaxNode, method: &SyntaxNode) -> Option<String> {
    let written = text(side);
    let called = length_of(&written);
    if called.is_some() || !plain(&written) {
        called
    } else {
        held_length(&written, method)
    }
}

fn length_of(written: &str) -> Option<String> {
    written
        .strip_suffix(LENGTH_CALL)
        .filter(|receiver| plain(receiver))
        .map(str::to_owned)
}

/// Whether the text is a chain of names, so that reading it twice has no effect.
pub(super) fn plain(written: &str) -> bool {
    !written.is_empty()
        && written
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'))
}

fn held_length(name: &str, method: &SyntaxNode) -> Option<String> {
    let declared = format!("{name}=");
    let declarators: Vec<String> = all_descendants(method)
        .into_iter()
        .filter(|node| node.kind == "variableDeclarator")
        .map(text)
        .filter(|written| written.starts_with(&declared))
        .collect();
    // The declaration is the one write of the local, so it still holds the length.
    if declarators.len() != 1 || changes(method, &[name.to_owned()]) != 1 {
        return None;
    }
    length_of(&declarators[0][declared.len()..])
}

/// Whether a name of `names` is assigned or stepped below `node`.
pub(super) fn assigned(node: &SyntaxNode, names: &[String]) -> bool {
    changes(node, names) > 0
}

fn changes(node: &SyntaxNode, names: &[String]) -> usize {
    let found = leaves(node);
    (0..found.len())
        .filter(|&index| found[index].kind == IDENTIFIER)
        .filter(|&index| names.contains(&text(found[index])))
        .filter(|&index| writes(&found, index))
        .count()
}

fn writes(found: &[&SyntaxNode], index: usize) -> bool {
    let after = found.get(index + 1).map(|next| text(next)).is_some_and(|next| {
        ASSIGNMENTS.contains(&next.as_str()) || STEPS.contains(&next.as_str())
    });
    after || index > 0 && STEPS.contains(&text(found[index - 1]).as_str())
}
