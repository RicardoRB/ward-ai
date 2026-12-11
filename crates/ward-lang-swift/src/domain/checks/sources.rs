//! Checks of how a whole file is written: its name, its line endings and the end of its text.
use super::trees::{child, descendants, end_line, leaves, token};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};

/// A span of one position of the file.
fn point(line: usize, column: usize, offset: usize) -> Option<Span> {
    Span::new(line, column, line, column, offset, offset).ok()
}

/// `swift-newline-at-end-of-file`: a file whose last line has no line ending.
#[must_use]
pub fn newline_at_end_of_file(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let text = unit.text();
    if text.is_empty() || text.ends_with(['\n', '\r']) {
        return Vec::new();
    }
    let line = text.matches('\n').count() + 1;
    let last = text.rsplit('\n').next().unwrap_or_default();
    let offset = text.chars().count();
    point(line, last.chars().count() + 1, offset).into_iter().collect()
}

/// `swift-line-ending`: the first line that ends with a carriage return before its line feed.
#[must_use]
pub fn line_ending(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let text = unit.text();
    let Some(position) = text.find("\r\n") else {
        return Vec::new();
    };
    let before = &text[..position];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or_default().chars().count() + 1;
    point(line, column, before.chars().count()).into_iter().collect()
}

/// `swift-file-name-no-space`: a file whose name holds a space.
#[must_use]
pub fn file_name_no_space(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let name = unit.path().rsplit('/').next().unwrap_or_default();
    if name.contains(' ') { point(1, 1, 0).into_iter().collect() } else { Vec::new() }
}

/// `swift-array-trailing-comma`: the last element of an array literal that closes on a later line
/// than the element ends, with no comma after it.
#[must_use]
pub fn array_trailing_comma(root: &SyntaxNode) -> Vec<Span> {
    let literals = std::iter::once(root).filter(|node| node.kind == "array_literal").chain(descendants(root, "array_literal"));
    literals.filter_map(missing_comma).collect()
}

fn missing_comma(literal: &SyntaxNode) -> Option<Span> {
    let mut items = child(literal, "array_literal_items")?;
    while let Some(rest) = child(items, "array_literal_items") {
        items = rest;
    }
    let last = child(items, "array_literal_item")?;
    let closing = literal.children.last().filter(|part| token(part) == Some("]"))?;
    let comma = leaves(items).last().is_some_and(|leaf| token(leaf) == Some(","));
    (!comma && closing.span.start_line() > end_line(last)).then_some(last.span)
}
