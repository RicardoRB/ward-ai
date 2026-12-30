//! Tree helpers the Swift checks share, as `SwiftTrees`, `SwiftNodes` and `SwiftSyntax` give them.
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The text of a token leaf.
#[must_use]
pub fn token(node: &SyntaxNode) -> Option<&str> {
    node.fields.get("text").map(String::as_str)
}

/// The token leaves of `node`, comments left out.
#[must_use]
pub fn leaves(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    collect_leaves(node, &mut out);
    out
}

fn collect_leaves<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    if node.children.is_empty() {
        if node.fields.contains_key("text") && node.kind != "comment" {
            out.push(node);
        }
        return;
    }
    node.children
        .iter()
        .for_each(|child| collect_leaves(child, out));
}

/// The last part of an `attribute_name`: `SwiftUI.State` names the same attribute as `State`.
#[must_use]
pub fn attribute_name(name: &SyntaxNode) -> String {
    let written = compact(name);
    written.rsplit('.').next().unwrap_or_default().to_owned()
}

/// The line where `node` really ends: a token that spans lines, such as a multi-line string, ends on a
/// later line than the token's own line, which the tree span of the token does not show.
#[must_use]
pub fn end_line(node: &SyntaxNode) -> usize {
    let Some(last) = leaves(node).last().copied() else {
        return node.span.end_line();
    };
    let newlines = token(last).map_or(0, |text| text.matches('\n').count());
    node.span.end_line().max(last.span.start_line() + newlines)
}

/// The texts of the token leaves of `node`, joined without spaces.
#[must_use]
pub fn compact(node: &SyntaxNode) -> String {
    leaves(node).into_iter().filter_map(token).collect()
}

/// Every token text below `node`, comments included, as `SwiftSyntax.textOf` joins them.
#[must_use]
pub fn text_of(node: &SyntaxNode) -> String {
    let mut out = String::new();
    append_text(node, &mut out);
    out
}

fn append_text(node: &SyntaxNode, out: &mut String) {
    if let Some(text) = token(node) {
        out.push_str(text);
    }
    node.children
        .iter()
        .for_each(|child| append_text(child, out));
}

/// Whether a token leaf of `node` has the text `text`.
#[must_use]
pub fn has_token(node: &SyntaxNode, text: &str) -> bool {
    leaves(node)
        .into_iter()
        .any(|leaf| token(leaf) == Some(text))
}

/// The first child of kind `kind`.
#[must_use]
pub fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

/// The children of kind `kind`.
pub fn children<'a>(node: &'a SyntaxNode, kind: &'a str) -> impl Iterator<Item = &'a SyntaxNode> {
    node.children.iter().filter(move |child| child.kind == kind)
}

/// The descendants of kind `kind` in document order, `node` itself left out.
#[must_use]
pub fn descendants<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let mut out = Vec::new();
    node.children
        .iter()
        .for_each(|child| collect_kind(child, kind, &mut out));
    out
}

fn collect_kind<'a>(node: &'a SyntaxNode, kind: &str, out: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        out.push(node);
    }
    node.children
        .iter()
        .for_each(|child| collect_kind(child, kind, out));
}

/// The nodes of kind `kind` below `node` that have no ancestor of that kind below `node`.
#[must_use]
pub fn outermost<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let mut out = Vec::new();
    for child in &node.children {
        if child.kind == kind {
            out.push(child);
        } else {
            out.extend(outermost(child, kind));
        }
    }
    out
}

/// The empty span right after a token, as `SwiftTrees.after` places a finding.
#[must_use]
pub fn after(token: &SyntaxNode) -> Span {
    let end = token.span;
    let column = end.end_column() + 1;
    Span::new(
        end.end_line(),
        column,
        end.end_line(),
        column,
        end.end_offset(),
        end.end_offset(),
    )
    .unwrap_or(end)
}

/// The byte offset of the UTF-16 offset `units` of `text`.
#[must_use]
pub fn utf8_offset(text: &str, units: usize) -> usize {
    let mut seen = 0;
    for (index, c) in text.char_indices() {
        if seen >= units {
            return index;
        }
        seen += c.len_utf16();
    }
    text.len()
}
