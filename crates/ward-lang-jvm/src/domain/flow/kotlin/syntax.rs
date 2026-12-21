//! Reading the Kotlin syntax tree for control flow: the parts of a node without noise, the
//! wrappers one value sits in, labels, and the spans the lowering makes.

use ward_analysis_api::domain::ir::{Span, SyntaxNode};

pub(super) const THROW: &str = "throw";
const NOISE: [&str; 3] = ["comment", "error", "NL"];
const WRAPPERS: [&str; 20] = [
    "statement",
    "loopExpression",
    "blockLevelExpression",
    "controlStructureBody",
    "expression",
    "disjunction",
    "conjunction",
    "equalityComparison",
    "comparison",
    "namedInfix",
    "elvisExpression",
    "infixFunctionCall",
    "rangeExpression",
    "additiveExpression",
    "multiplicativeExpression",
    "typeRHS",
    "prefixUnaryExpression",
    "postfixUnaryExpression",
    "atomicExpression",
    "conditionalExpression",
];
const PREFIX_MARKS: [&str; 2] = ["labelDefinition", "annotations"];

/// The children of `node` that are neither comments, errors nor line breaks.
pub(super) fn parts(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .filter(|child| !NOISE.contains(&child.kind.as_str()))
        .collect()
}

/// The first part of `node` of `kind`.
pub(super) fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    parts(node).into_iter().find(|part| part.kind == kind)
}

/// The parts of `node` of `kind`.
pub(super) fn children<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    parts(node)
        .into_iter()
        .filter(|part| part.kind == kind)
        .collect()
}

/// Whether a token part of `node` is `text`.
pub(super) fn has_token(node: &SyntaxNode, text: &str) -> bool {
    parts(node)
        .into_iter()
        .any(|part| part.children.is_empty() && token_text(part) == text)
}

/// The text of a token, empty for a rule node.
pub(super) fn token_text(node: &SyntaxNode) -> &str {
    node.fields.get("text").map_or("", String::as_str)
}

/// The text of every token under `node`, comments left out.
pub(super) fn text(node: &SyntaxNode) -> String {
    let mut written = String::new();
    append(node, &mut written);
    written
}

fn append(node: &SyntaxNode, written: &mut String) {
    if node.kind == "comment" {
        return;
    }
    if node.children.is_empty() {
        written.push_str(token_text(node));
        return;
    }
    node.children.iter().for_each(|child| append(child, written));
}

/// `node` without the wrappers that hold one part, or a labelled one.
pub(super) fn unwrap(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while is_wrapper(current) {
        let inner = parts(current);
        if inner.len() == 1 {
            current = inner[0];
        } else if is_labelled(current) {
            current = inner[inner.len() - 1];
        } else {
            break;
        }
    }
    current
}

/// Whether `node` is a layer that may wrap one value.
pub(super) fn is_wrapper(node: &SyntaxNode) -> bool {
    WRAPPERS.contains(&node.kind.as_str())
}

/// Whether evaluating `node` may throw: a call, `throw` or `!!`.
pub(super) fn may_throw(node: &SyntaxNode) -> bool {
    if node.kind == "callSuffix" {
        return true;
    }
    if node.children.is_empty() {
        let token = token_text(node);
        return token == THROW || token == "!!";
    }
    node.children.iter().any(may_throw)
}

/// A span from the start of `first` to the end of `last`.
pub(super) fn between(first: Span, last: Span) -> Span {
    span(
        (first.start_line(), first.start_column(), first.start_offset()),
        (last.end_line(), last.end_column(), last.end_offset()),
        first,
    )
}

/// The empty span at the start of `node`.
pub(super) fn start_of(node: Span) -> Span {
    let at = (node.start_line(), node.start_column(), node.start_offset());
    span(at, at, node)
}

/// A span between two `(line, column, offset)` positions, or `fallback` when they make none.
pub(super) fn span(start: (usize, usize, usize), end: (usize, usize, usize), fallback: Span) -> Span {
    Span::new(start.0, start.1, end.0, end.1, start.2, end.2).unwrap_or(fallback)
}

/// Whether `outer` holds `inner`.
pub(super) const fn contains(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// A synthetic node of `kind` over `span`.
pub(super) fn node(kind: &str, span: Span, children: Vec<SyntaxNode>) -> SyntaxNode {
    let mut made = SyntaxNode::leaf(kind.to_owned(), span);
    made.children = children.into();
    made
}

/// The label a statement carries, if it has one.
pub(super) fn label_of(node: &SyntaxNode) -> Option<String> {
    let mut current = node;
    while is_wrapper(current) {
        let inner = parts(current);
        if is_labelled(current) {
            return label_name(inner[0]);
        }
        if inner.len() != 1 {
            return None;
        }
        current = inner[0];
    }
    None
}

/// Whether `node` is a prefix expression made of labels and annotations before its value.
pub(super) fn is_labelled(node: &SyntaxNode) -> bool {
    let inner = parts(node);
    node.kind == "prefixUnaryExpression"
        && inner.len() > 1
        && inner[..inner.len() - 1]
            .iter()
            .all(|part| PREFIX_MARKS.contains(&part.kind.as_str()) || is_mark(part))
}

fn is_mark(part: &SyntaxNode) -> bool {
    part.kind == "prefixUnaryOperation"
        && parts(part)
            .into_iter()
            .all(|inner| PREFIX_MARKS.contains(&inner.kind.as_str()))
}

fn label_name(mark: &SyntaxNode) -> Option<String> {
    let definition = if mark.kind == "labelDefinition" {
        Some(mark)
    } else {
        first_label(mark)
    } ?;
    Some(without_at(&text(definition)))
}

fn first_label(node: &SyntaxNode) -> Option<&SyntaxNode> {
    parts(node).into_iter().find_map(|part| {
        if part.kind == "labelDefinition" {
            Some(part)
        } else {
            first_label(part)
        }
    })
}

/// A label definition's text without its `@`.
pub(super) fn without_at(written: &str) -> String {
    written.strip_suffix('@').unwrap_or(written).to_owned()
}
