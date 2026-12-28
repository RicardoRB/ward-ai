//! The conditions of a [`Condition`] on the text of the node, its parent, the file and an ancestor.
use super::super::walk::{Visit, first_leaf, leaf_text, leaves, text};
use super::condition::Condition;
use super::scope::ScopeNodes;
use crate::domain::regex::JavaRegex;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The keywords a pattern may name with a leading `^keyword`.
const KEYWORDS: [&str; 14] = [
    "assert",
    "new",
    "if",
    "for",
    "while",
    "do",
    "return",
    "throw",
    "try",
    "switch",
    "synchronized",
    "catch",
    "else",
    "super",
];

/// Whether a token of `node` that `pattern` matches whole sits on a later line than the token before it.
fn starts_a_line(pattern: &JavaRegex, node: &SyntaxNode) -> bool {
    leaves(node)
        .windows(2)
        .any(|pair| pair[1].span.start_line() > pair[0].span.end_line() && pattern.is_whole_match(leaf_text(pair[1])))
}

/// Whether a token of `node` that `pattern` matches whole is the last on its line, the next token being on a later one.
fn ends_a_line(pattern: &JavaRegex, node: &SyntaxNode) -> bool {
    leaves(node)
        .windows(2)
        .any(|pair| pair[1].span.start_line() > pair[0].span.end_line() && pattern.is_whole_match(leaf_text(pair[0])))
}

pub(super) fn found(pattern: Option<&JavaRegex>, text: &str) -> bool {
    pattern.is_some_and(|p| p.is_match(text))
}

impl Condition {
    pub(super) fn surrounding_text_ok<'a>(&self, visit: &Visit<'a>, nodes: &ScopeNodes<'a>) -> bool {
        self.parent_text_ok(visit)
            && self.root_text_ok(visit)
            && self.not_parent_text_ok(visit)
            && self.scope_text_ok(visit, nodes)
            && self.not_ancestor_text_ok(visit)
    }

    pub(super) fn own_text_ok(&self, visit: &Visit<'_>) -> bool {
        self.text.as_ref().is_none_or(|pattern| {
            keyword_starts(pattern.pattern(), visit.node) && pattern.is_match(&text(visit.node))
        }) && self.not_line_start_token.as_ref().is_none_or(|pattern| !starts_a_line(pattern, visit.node))
            && self.not_line_end_token.as_ref().is_none_or(|pattern| !ends_a_line(pattern, visit.node))
    }

    pub(super) fn parent_text_ok(&self, visit: &Visit<'_>) -> bool {
        self.parent_text.is_none()
            || visit
                .parent()
                .is_some_and(|p| found(self.parent_text.as_ref(), &text(p)))
    }

    pub(super) fn not_parent_text_ok(&self, visit: &Visit<'_>) -> bool {
        self.not_parent_text.is_none()
            || visit
                .parent()
                .is_none_or(|p| !found(self.not_parent_text.as_ref(), &text(p)))
    }

    pub(super) fn root_text_ok(&self, visit: &Visit<'_>) -> bool {
        self.not_root_text.is_none()
            || visit
                .ancestors
                .first()
                .is_none_or(|root| !found(self.not_root_text.as_ref(), &text(root)))
    }

    pub(super) fn not_ancestor_text_ok(&self, visit: &Visit<'_>) -> bool {
        self.ancestor.not_text.is_none()
            || visit
                .ancestors
                .iter()
                .rev()
                .find(|a| self.ancestor.kinds.contains(a.kind.as_str()))
                .is_none_or(|a| !found(self.ancestor.not_text.as_ref(), &text(a)))
    }
}

/// Splits a regular expression at its top-level `|`.
fn alternatives(regex: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start, mut skip) = (0_i32, 0, false);
    for (index, c) in regex.char_indices() {
        if skip {
            skip = false;
            continue;
        }
        match c {
            '\\' => skip = true,
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '|' if depth == 0 => {
                parts.push(&regex[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&regex[start..]);
    parts
}

/// The keyword that `^keyword` opens `alternative` with, when it is one of [`KEYWORDS`].
fn leading_keyword(alternative: &str) -> Option<&str> {
    let rest = alternative.strip_prefix('^')?;
    let word_end = rest
        .find(|c: char| !c.is_ascii_lowercase())
        .unwrap_or(rest.len());
    let word = &rest[..word_end];
    let glued = rest[word_end..]
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic());
    (!glued && KEYWORDS.contains(&word)).then_some(word)
}

/// A pattern whose every alternative starts with `^keyword` only matches nodes whose first token is
/// one of those keywords.
fn keyword_starts(pattern: &str, node: &SyntaxNode) -> bool {
    let Some(keywords) = alternatives(pattern)
        .into_iter()
        .map(leading_keyword)
        .collect::<Option<Vec<_>>>()
    else {
        return true;
    };
    first_leaf(node).is_none_or(|first| keywords.contains(&leaf_text(first)))
}
