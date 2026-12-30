//! `MaybeUninit::uninit().assume_init()` as the value of an array or a tuple of `MaybeUninit`, which needs no
//! initialisation: the declared type of the `let`, or the return type of the function it ends, says so.
use super::declared_paths::is_standard;
use crate::domain::trees::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The values of the file that the declared type makes an array or tuple of `MaybeUninit`.
pub fn arrays_of_uninit(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    if is_standard(root, "MaybeUninit") {
        visit(root, &mut found);
    }
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    let value = match node.kind.as_str() {
        "letStatement" => child(node, "type_")
            .map(text)
            .filter(|written| is_uninit_group(written))
            .and_then(|_| child(node, "expression")),
        "function_" => child(node, "functionReturnType")
            .map(text)
            .filter(|written| is_uninit_group(written.trim_start_matches("->")))
            .and_then(|_| child(node, "blockExpression")),
        _ => None,
    };
    if let Some(value) = value {
        tail_values(value, found);
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// The spans of `value` and of what a block or an `unsafe` block in its place ends with.
fn tail_values(value: &SyntaxNode, found: &mut Vec<Span>) {
    if value.kind == "expression" {
        found.push(value.span);
    }
    let inner = match value.kind.as_str() {
        "blockExpression" => child(value, "statements").and_then(|s| s.children.last()),
        "statement" | "expressionStatement" | "expression" | "expressionWithBlock" | "unsafeBlockExpression" => {
            value.children.iter().find(|c| {
                matches!(
                    c.kind.as_str(),
                    "expressionStatement" | "expressionWithBlock" | "unsafeBlockExpression" | "blockExpression"
                )
            })
        }
        _ => None,
    };
    if let Some(inner) = inner {
        tail_values(inner, found);
    }
}

/// Whether a written type is an array of `MaybeUninit`, at any depth, or a tuple of only those.
fn is_uninit_group(written: &str) -> bool {
    if let Some(array) = written.strip_prefix('[') {
        return is_uninit(array) || is_uninit_group(array);
    }
    written
        .strip_prefix('(')
        .and_then(|inner| inner.strip_suffix(')'))
        .is_some_and(|inner| {
            let elements = top_level(inner);
            !elements.is_empty() && elements.iter().all(|one| is_uninit(one) || is_uninit_group(one))
        })
}

fn is_uninit(written: &str) -> bool {
    let name = ["std::mem::", "core::mem::", "mem::"]
        .iter()
        .find_map(|path| written.strip_prefix(path))
        .unwrap_or(written);
    name.starts_with("MaybeUninit<")
}

/// The parts of `list` between the commas that no bracket holds, without the empty one after a last comma.
fn top_level(list: &str) -> Vec<&str> {
    let (mut depth, mut start) = (0_i32, 0);
    let mut parts = Vec::new();
    for (at, c) in list.char_indices() {
        match c {
            '<' | '[' | '(' => depth += 1,
            '>' | ']' | ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&list[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&list[start..]);
    parts.retain(|part| !part.is_empty());
    parts
}
