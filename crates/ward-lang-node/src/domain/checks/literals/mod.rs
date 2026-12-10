//! The literals checks of TypeScript and JavaScript rules: the escapes of strings and templates,
//! regular expressions, numbers, whitespace and constant operands.

pub mod backreference;
pub mod constant_binary;
pub mod escapes;
pub mod magic;
mod magic_roles;
pub mod misleading;
mod number;
pub mod precision;
pub mod regex;
mod regex_syntax;
pub mod whitespace;

use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const TEXT: &str = "text";

/// The text of the leaves below a node, in order, comments included, as the Java `LeafText` reads
/// it; a leaf's own text is its text.
fn leaf_text(node: &SyntaxNode) -> String {
    let mut out = String::new();
    append(node, &mut out);
    out
}

fn append(node: &SyntaxNode, out: &mut String) {
    if node.children.is_empty() {
        out.push_str(node.fields.get(TEXT).map_or("", String::as_str));
        return;
    }
    for child in &node.children {
        append(child, out);
    }
}

/// Every leaf below a node, comments included, in source order.
fn all_leaves(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    collect_leaves(node, &mut out);
    out
}

fn collect_leaves<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t SyntaxNode>) {
    if node.children.is_empty() {
        out.push(node);
        return;
    }
    for child in &node.children {
        collect_leaves(child, out);
    }
}

/// Every node of one of `kinds` below `root`, `root` included, in source order.
fn nodes_of<'t>(root: &'t SyntaxNode, kinds: &[&str]) -> Vec<&'t SyntaxNode> {
    let mut out = Vec::new();
    collect_nodes(root, kinds, &mut out);
    out
}

fn collect_nodes<'t>(node: &'t SyntaxNode, kinds: &[&str], out: &mut Vec<&'t SyntaxNode>) {
    if kinds.contains(&node.kind.as_str()) {
        out.push(node);
    }
    for child in &node.children {
        collect_nodes(child, kinds, out);
    }
}

/// The span of one character at a line, column and offset.
fn char_span(line: usize, column: usize, offset: usize) -> Option<Span> {
    Span::new(line, column, line, column + 1, offset, offset + 1).ok()
}

/// The span of the character `index` characters after the start of `span`, on its line.
fn shifted(span: Span, index: usize) -> Option<Span> {
    char_span(
        span.start_line(),
        span.start_column() + index,
        span.start_offset() + index,
    )
}

/// The index of the last `wanted` in `chars`.
fn last_index(chars: &[char], wanted: char) -> Option<usize> {
    chars.iter().rposition(|c| *c == wanted)
}
