//! The ktlint checks that read comments: consecutive comments, KDoc placement and single-line
//! block comments.
use super::index_of;
use crate::domain::checks::kotlin::source_tokens::{
    NEWLINE, comment_type, is_block, is_comment, is_kdoc, text_of, tokens,
};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, RuleCheck, Visit, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The newlines that make a blank line between two comments.
const BLANK_LINE_NEWLINES: usize = 2;

/// Reports a comment that directly follows another one in a way ktlint's
/// `no-consecutive-comments` disallows: after a KDoc, a block after a block, or two comments of
/// different types without a blank line between them. End-of-line comments may follow each other.
pub struct ConsecutiveCommentsCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for ConsecutiveCommentsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        let mut previous: Option<&SyntaxNode> = None;
        let mut newlines = 0;
        for token in tokens(root) {
            if is_comment(token) && !is_directive(text_of(token)) {
                if previous.is_some_and(|before| disallowed(before, token, newlines)) {
                    found.push(RuleMatch::at(token.span, self.message.clone()));
                }
                previous = Some(token);
                newlines = 0;
            } else if token.kind == NEWLINE {
                newlines += text_of(token).matches('\n').count();
            } else {
                previous = None;
            }
        }
        found
    }
}

fn disallowed(previous: &SyntaxNode, current: &SyntaxNode, newlines: usize) -> bool {
    if newlines >= BLANK_LINE_NEWLINES {
        return false;
    }
    let before = comment_type(previous);
    let after = comment_type(current);
    if before == "kdoc" || before == "block" && after == "block" {
        return true;
    }
    if before == "eol" && after == "eol" {
        return false;
    }
    before == after || newlines < BLANK_LINE_NEWLINES
}

/// Reports a KDoc that documents nothing, as ktlint's `kdoc` rule does: one that is not directly
/// before a declaration, or one inside a declaration.
pub struct KdocPlacementCheck {
    /// The message of each finding.
    pub message: String,
}

const WRAPPERS: [&str; 5] = [
    "topLevelObject",
    "classMemberDeclaration",
    "declaration",
    "statement",
    "enumEntries",
];
const DOCUMENTABLE: [&str; 11] = [
    "classDeclaration",
    "objectDeclaration",
    "companionObject",
    "functionDeclaration",
    "propertyDeclaration",
    "typeAlias",
    "enumEntry",
    "secondaryConstructor",
    "functionValueParameter",
    "classParameter",
    "parameter",
];
const SKIPPED: [&str; 6] = [
    NEWLINE,
    "anysemi",
    COMMENT_KIND,
    "preamble",
    "packageHeader",
    "importList",
];
const CLIMBABLE: [&str; 7] = [
    "classMemberDeclaration",
    "semi",
    "anysemi",
    "packageHeader",
    "importList",
    "importHeader",
    "preamble",
];

impl RuleCheck for KdocPlacementCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == COMMENT_KIND)
            .into_iter()
            .filter(|visit| is_kdoc(visit.node) && !is_placed(visit))
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}

fn is_placed(visit: &Visit) -> bool {
    let mut node = visit.node;
    for parent in visit.ancestors.iter().rev() {
        // The parser gives a companion object with no body the comment that follows it.
        let trailing = parent.kind == "companionObject"
            && !parent.children.iter().any(|child| child.kind == "classBody");
        if DOCUMENTABLE.contains(&parent.kind.as_str()) && !trailing {
            return false;
        }
        if let Some(next) = next_significant(&parent.children, node) {
            return is_documentable(next);
        }
        if !CLIMBABLE.contains(&parent.kind.as_str()) && !trailing {
            return false;
        }
        node = parent;
    }
    false
}

fn next_significant<'a>(siblings: &'a [SyntaxNode], node: &SyntaxNode) -> Option<&'a SyntaxNode> {
    let start = index_of(siblings, node).map_or(0, |index| index + 1);
    siblings[start..]
        .iter()
        .find(|sibling| !SKIPPED.contains(&sibling.kind.as_str()))
}

fn is_documentable(node: &SyntaxNode) -> bool {
    let mut current = node;
    while WRAPPERS.contains(&current.kind.as_str()) {
        match current
            .children
            .iter()
            .find(|child| !SKIPPED.contains(&child.kind.as_str()))
        {
            Some(first) => current = first,
            None => return false,
        }
    }
    DOCUMENTABLE.contains(&current.kind.as_str())
}

/// Reports a block comment on one line that ends its line, as ktlint's
/// `no-single-line-block-comment` does: it could be an end-of-line comment.
pub struct SingleLineBlockCommentCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for SingleLineBlockCommentCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let tokens = tokens(root);
        let mut found = Vec::new();
        for (index, token) in tokens.iter().enumerate() {
            if single_line_block(token) && ends_line(&tokens, index) {
                found.push(RuleMatch::at(token.span, self.message.clone()));
            }
        }
        found
    }
}

fn single_line_block(token: &SyntaxNode) -> bool {
    is_comment(token) && is_block(token) && !text_of(token).contains('\n') && !is_range_directive(token)
}

/// `/* ktlint-disable */` and `/* ktlint-enable */` open and close a range of lines; the
/// end-of-line form covers one line only.
fn is_range_directive(token: &SyntaxNode) -> bool {
    let body = text_of(token).trim_start_matches("/*").trim_start();
    body.starts_with("ktlint-disable") || body.starts_with("ktlint-enable")
}

fn ends_line(tokens: &[&SyntaxNode], index: usize) -> bool {
    tokens
        .get(index + 1)
        .is_none_or(|next| next.kind == NEWLINE || next.kind == "EOF")
}

/// A ktlint directive such as `// ktlint-disable filename` or `/* ktlint-enable x */`.
fn is_directive(text: &str) -> bool {
    text.starts_with("/* ktlint-") || text.starts_with("// ktlint-")
}
