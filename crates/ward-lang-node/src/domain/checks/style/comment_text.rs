//! The check of comments written as JSX text, Biome's `noCommentText`.

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const SLASH: char = '/';
const STAR: char = '*';
const COLON: char = ':';
const NEWLINE: char = '\n';

/// Reports a comment written as JSX text, a line comment or a block comment, at the comment's
/// start. A line comment inside a URL (`://`) and an unterminated block comment are not reported.
#[derive(Debug, Clone)]
pub struct CommentTextCheck {
    message: String,
}

/// The index of `wanted` in `raw` at or after `from`.
fn index_of(raw: &[char], wanted: &[char], from: usize) -> Option<usize> {
    (from..raw.len()).find(|at| raw[*at..].starts_with(wanted))
}

/// Records a comment that starts at the slash, and returns the index after it.
fn comment_at(raw: &[char], index: usize, base: usize, starts: &mut Vec<usize>) -> usize {
    let next = raw[index + 1];
    if next == SLASH && (index == 0 || raw[index - 1] != COLON) {
        starts.push(base + index);
        return index_of(raw, &[NEWLINE], index).map_or(raw.len(), |newline| newline + 1);
    }
    if next == STAR {
        let Some(end) = index_of(raw, &[STAR, SLASH], index + 2) else {
            return raw.len();
        };
        starts.push(base + index);
        return end + 2;
    }
    index + 2
}

/// The offsets in the source where a comment starts within one JSX text node.
fn comment_starts(node: &SyntaxNode, source: &[char]) -> Vec<usize> {
    let base = node.span.start_offset();
    let end = node.span.end_offset().min(source.len());
    let raw = source.get(base..end).unwrap_or_default();
    let mut starts = Vec::new();
    let mut index = 0;
    while index + 1 < raw.len() {
        index = if raw[index] == SLASH {
            comment_at(raw, index, base, &mut starts)
        } else {
            index + 1
        };
    }
    starts
}

impl CommentTextCheck {
    /// The check with the message of each finding.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn at(&self, source: &[char], offset: usize) -> Option<RuleMatch> {
        let mut line = 1;
        let mut line_start = 0;
        for (i, c) in source.iter().enumerate().take(offset) {
            if *c == NEWLINE {
                line += 1;
                line_start = i + 1;
            }
        }
        let column = offset - line_start + 1;
        let span = Span::new(line, column, line, column + 1, offset, offset + 2).ok()?;
        Some(RuleMatch::at(span, self.message.clone()))
    }
}

impl RuleCheck for CommentTextCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let source: Vec<char> = unit.text().chars().collect();
        visits(root, &|kind| kind == "jsxText")
            .into_iter()
            .flat_map(|visit| comment_starts(visit.node, &source))
            .filter_map(|offset| self.at(&source, offset))
            .collect()
    }
}
