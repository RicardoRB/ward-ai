//! Java checks on comments and on the end of a file: comments that follow code on their line,
//! block comments that read like Javadoc, and a last line without a line ending.
use super::support::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaf_text, leaves};

const COMMENT: &str = "comment";
const CLOSERS: [&str; 3] = ["}", ")", ";"];
const BLOCK_TAGS: [&str; 9] = [
    "@param", "@return", "@throws", "@exception", "@see", "@since", "@author", "@deprecated", "@version",
];

fn comment_text(node: &SyntaxNode) -> &str {
    node.fields.get("text").map_or("", String::as_str)
}

fn comments(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    all_descendants(root).into_iter().filter(|n| n.kind == COMMENT).collect()
}

fn precedes(token: &SyntaxNode, comment: Span) -> bool {
    token.span.end_line() == comment.start_line() && token.span.end_column() < comment.start_column()
}

/// A comment that follows code on its line; a line that only closes a block or a call is allowed.
pub fn trailing_comment() -> FindBoxed {
    Box::new(|root, _| {
        let tokens = leaves(root);
        comments(root)
            .into_iter()
            .filter(|c| tokens.iter().any(|t| precedes(t, c.span) && !CLOSERS.contains(&leaf_text(t))))
            .map(|c| Hit::at(c.span))
            .collect()
    })
}

fn tag_at_line_start(line: &str) -> bool {
    let body = line.trim().trim_start_matches('*').trim_start();
    BLOCK_TAGS.iter().any(|tag| body.starts_with(tag))
}

fn reads_like_javadoc(written: &str) -> bool {
    let block = written.starts_with("/*") && !written.starts_with("/**") && !written.starts_with("/*!");
    block && (written.lines().any(tag_at_line_start) || written.contains("{@link") || written.contains("{@code"))
}

/// A `/* */` comment that holds Javadoc tags and so is not read as Javadoc.
pub fn almost_javadoc() -> FindBoxed {
    Box::new(|root, _| {
        comments(root).into_iter().filter(|c| reads_like_javadoc(comment_text(c))).map(|c| Hit::at(c.span)).collect()
    })
}

/// A file whose last line has no line ending.
pub fn newline_at_end_of_file() -> FindBoxed {
    Box::new(|_, unit| {
        let source = unit.text();
        if source.is_empty() || source.ends_with(['\n', '\r']) {
            return Vec::new();
        }
        let line = source.matches('\n').count() + 1;
        let last = source.rsplit('\n').next().unwrap_or_default();
        let column = last.chars().count().max(1);
        let offset = source.chars().count();
        let span = Span::new(line, column, line, column, offset.saturating_sub(1), offset);
        span.map(|s| vec![Hit::at(s)]).unwrap_or_default()
    })
}
