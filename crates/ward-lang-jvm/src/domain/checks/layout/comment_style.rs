//! Java checks on comments and on the end of a file: comments that follow code on their line,
//! block comments that read like Javadoc, and a last line without a line ending.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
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

/// Whether `token` is code that stands on the line where `comment` ends, after it. A brace that
/// closes a block and a semicolon are not: the comment still ends what the line says.
fn code_follows(token: &SyntaxNode, comment: Span) -> bool {
    token.kind != COMMENT
        && token.kind != "EOF"
        && !["", "}", ";"].contains(&leaf_text(token).trim())
        && token.span.start_line() == comment.end_line()
        && token.span.start_column() >= comment.end_column()
}

/// Whether `comment` is all that a body holds: a brace opens right before it and closes it on the
/// same line, with nothing but comments between.
fn alone_in_braces(tokens: &[&SyntaxNode], comment: Span) -> bool {
    let before = tokens.iter().rev().find(|t| t.kind != COMMENT && precedes(t, comment));
    let after = tokens.iter().find(|t| {
        t.kind != COMMENT && t.kind != "EOF" && !leaf_text(t).is_empty() && follows(t, comment)
    });
    before.is_some_and(|t| leaf_text(t) == "{")
        && after.is_some_and(|t| leaf_text(t) == "}" && t.span.start_line() == comment.end_line())
}

/// A comment that follows code on its line and ends that line; a line that only closes a block or a
/// call is allowed, as is a comment that is all a body holds.
pub fn trailing_comment() -> FindBoxed {
    Box::new(|root, _| {
        let tokens = leaves(root);
        comments(root)
            .into_iter()
            .filter(|c| tokens.iter().any(|t| precedes(t, c.span) && !CLOSERS.contains(&leaf_text(t))))
            .filter(|c| !tokens.iter().any(|t| code_follows(t, c.span)))
            .filter(|c| !alone_in_braces(&tokens, c.span))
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

/// The argument expressions of every call, as the ends of the expressions.
fn argument_ends(root: &SyntaxNode) -> Vec<(usize, usize)> {
    all_descendants(root)
        .into_iter()
        .filter(|n| n.kind == "arguments")
        .flat_map(|arguments| arguments.children.iter().filter(|c| c.kind == "expressionList"))
        .flat_map(|list| list.children.iter().filter(|c| c.kind == "expression"))
        .map(|argument| (argument.span.end_line(), argument.span.end_column()))
        .collect()
}

/// A block comment that follows an argument of a call, as in `f(false /* exclusive */)`; it does
/// not say which parameter it names, and the compiler cannot check it.
pub fn argument_trailing_comment() -> FindBoxed {
    Box::new(|root, _| {
        let tokens = leaves(root);
        let ends = argument_ends(root);
        comments(root)
            .into_iter()
            .filter(|c| comment_text(c).starts_with("/*"))
            .filter(|c| {
                let before = tokens.iter().rev().find(|t| precedes_or_at(t, c.span));
                let after = tokens.iter().find(|t| follows(t, c.span));
                before.is_some_and(|t| ends.contains(&(t.span.end_line(), t.span.end_column())))
                    && after.is_some_and(|t| matches!(leaf_text(t), "," | ")"))
            })
            .map(|c| Hit::at(c.span))
            .collect()
    })
}

fn precedes_or_at(token: &SyntaxNode, comment: Span) -> bool {
    (token.span.end_line(), token.span.end_column()) <= (comment.start_line(), comment.start_column())
}

fn follows(token: &SyntaxNode, comment: Span) -> bool {
    (token.span.start_line(), token.span.start_column()) >= (comment.end_line(), comment.end_column())
}
