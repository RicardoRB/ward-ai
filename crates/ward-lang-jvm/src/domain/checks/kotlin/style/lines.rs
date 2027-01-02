//! The checks of how braces, the equals sign of an expression body and the package header sit on
//! lines, which the tree shows through the lines its tokens start and end on.
use crate::domain::checks::kotlin::source_tokens::{children_of, is_comment, text_of, tokens};
use super::visits_of;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::RuleMatch;

const BRACE_BODIES: [&str; 3] = ["classBody", "enumClassBody", "block"];
const CONTINUATIONS: [&str; 2] = ["catchBlock", "finallyBlock"];
/// The blank lines between the package header and what follows it.
const BLANK_LINES: usize = 1;

/// The tokens of the file that are neither blanks nor comments, in source order.
fn code_tokens(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    tokens(root)
        .into_iter()
        .filter(|t| !text_of(t).trim().is_empty() && !is_comment(t))
        .collect()
}

/// The last token of `code` that starts before `node`.
fn before<'a>(code: &[&'a SyntaxNode], node: &SyntaxNode) -> Option<&'a SyntaxNode> {
    let at = code.partition_point(|t| t.span.start_offset() < node.span.start_offset());
    at.checked_sub(1).map(|index| code[index])
}

/// Each opening brace of a class, enum, function or statement body that starts a line of its own.
#[must_use]
pub fn left_curly(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let code = code_tokens(root);
    visits(root, &|k| BRACE_BODIES.contains(&k))
        .into_iter()
        .filter_map(|visit| visit.node.children.first().filter(|c| text_of(c) == "{"))
        .filter(|brace| {
            before(&code, brace).is_some_and(|p| p.span.end_line() < brace.span.start_line())
        })
        .map(|brace| RuleMatch::at(brace.span, message))
        .collect()
}

/// The `else`, `catch` and `finally` keywords that continue a statement after its closing brace.
fn continuations(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for visit in visits_of(root, "ifExpression") {
        let children = &visit.node.children;
        found.extend(children.iter().enumerate().filter(|(at, c)| text_of(c) == "else" && ends_in_block(&children[..*at])).map(|(_, c)| c));
    }
    for visit in visits(root, &|k| CONTINUATIONS.contains(&k)) {
        found.push(visit.node);
    }
    found
}

/// Whether the part of an `if` before its `else` is a braced block: only then does a closing brace
/// before the `else` belong to the `if`, and not to a lambda of a brace-less branch.
fn ends_in_block(before_else: &[SyntaxNode]) -> bool {
    let mut current = match before_else.iter().rev().find(|c| c.kind == "controlStructureBody") {
        Some(body) => body,
        None => return false,
    };
    while current.kind != "block" {
        let mut significant = current.children.iter().filter(|c| !is_comment(c) && c.kind != "NL");
        match (significant.next(), significant.next()) {
            (Some(only), None) => current = only,
            _ => return false,
        }
    }
    true
}

/// Each `else`, `catch` or `finally` that starts a line after the closing brace of the part before
/// it, where it belongs on the line of that brace.
#[must_use]
pub fn right_curly(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let code = code_tokens(root);
    continuations(root)
        .into_iter()
        .filter(|keyword| {
            before(&code, keyword).is_some_and(|p| {
                text_of(p) == "}" && p.span.end_line() < keyword.span.start_line()
            })
        })
        .map(|keyword| RuleMatch::at(first_line(keyword), message))
        .collect()
}

/// The span of the first token of `node`, so a finding on a long block marks its keyword.
fn first_line(node: &SyntaxNode) -> ward_analysis_api::domain::ir::Span {
    tokens(node).first().map_or(node.span, |t| t.span)
}

/// Each expression-bodied function whose equals sign is not on the line where the signature ends.
#[must_use]
pub fn equals_on_signature_line(
    root: &SyntaxNode,
    _unit: &SourceUnit,
    message: &str,
) -> Vec<RuleMatch> {
    let mut matches = Vec::new();
    for visit in visits_of(root, "functionDeclaration") {
        let children = &visit.node.children;
        let Some(at) = children.iter().position(|c| c.kind == "functionBody") else {
            continue;
        };
        let Some(equals) = children[at].children.first().filter(|c| text_of(c) == "=") else {
            continue;
        };
        if at > 0 && children[at - 1].span.end_line() < equals.span.start_line() {
            matches.push(RuleMatch::at(equals.span, message));
        }
    }
    matches
}

/// The package header when what follows it is not separated from it by exactly one blank line.
#[must_use]
pub fn package_spacing(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let Some(header) = visits_of(root, "packageHeader").into_iter().next() else {
        return Vec::new();
    };
    let Some(name) = children_of(header.node, "identifier").into_iter().next() else {
        return Vec::new();
    };
    let next = tokens(root).into_iter().find(|t| {
        t.span.start_offset() >= name.span.end_offset()
            && !text_of(t).trim().is_empty()
            && text_of(t) != ";"
            && t.span.start_line() != name.span.end_line()
    });
    match next {
        Some(next) if next.span.start_line() != name.span.end_line() + BLANK_LINES + 1 => {
            vec![RuleMatch::at(name.span, message)]
        }
        _ => Vec::new(),
    }
}
