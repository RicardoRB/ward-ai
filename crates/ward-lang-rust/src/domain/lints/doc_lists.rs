//! Lines of a doc comment that continue a list item at the wrong indentation.
use super::Found;
use super::doc_sections::{doc_runs, is_doc, visit_siblings};
use crate::domain::trees::text;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The most digits of an ordered list marker, and the most spaces after a marker before the text is code.
const MAX_MARKER_DIGITS: usize = 9;
const MAX_MARKER_SPACES: usize = 4;

/// A line after a list item that carries on its text with less indentation than the item text.
pub(super) fn doc_lazy_continuation(root: &SyntaxNode) -> Vec<Found> {
    scan(root, |indent, content| indent < content)
}

/// A line after a list item that carries on its text with more indentation than the item text.
pub(super) fn doc_overindented_list_items(root: &SyntaxNode) -> Vec<Found> {
    scan(root, |indent, content| indent > content)
}

fn scan(root: &SyntaxNode, wrong: fn(usize, usize) -> bool) -> Vec<Found> {
    let mut found = Vec::new();
    visit_siblings(root, &mut |siblings| {
        for run in doc_runs(siblings).iter().filter(|run| is_doc(run[0])) {
            let lines: Vec<(&SyntaxNode, String)> = run.iter().map(|c| (*c, line_of(c))).collect();
            found.extend(continuations(&lines, wrong));
        }
    });
    found
}

/// The text of a `///` comment after the marker and the one space that follows it.
fn line_of(comment: &SyntaxNode) -> String {
    let written = text(comment);
    let rest = written.strip_prefix("///").unwrap_or("");
    rest.strip_prefix(' ').unwrap_or(rest).trim_end().to_owned()
}

/// The comments whose line continues the text of a list item with the wrong indentation.
fn continuations(lines: &[(&SyntaxNode, String)], wrong: fn(usize, usize) -> bool) -> Vec<Found> {
    let mut found = Vec::new();
    let (mut content, mut after_blank, mut fenced) = (None, true, false);
    for (comment, line) in lines {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            (fenced, after_blank) = (!fenced, false);
        } else if fenced {
            continue;
        } else if trimmed.is_empty() {
            after_blank = true;
        } else if let Some(width) = marker_width(trimmed) {
            (content, after_blank) = (Some(indent + width), false);
        } else if trimmed.starts_with(['#', '>', '|']) {
            (content, after_blank) = (None, false);
        } else if let Some(column) = content {
            if after_blank && indent < column {
                content = None;
            } else if !after_blank && wrong(indent, column) {
                found.push(Found::sure(comment.span));
            }
            after_blank = false;
        }
    }
    found
}

/// The width of a list marker and the spaces after it, when the line starts with one.
fn marker_width(line: &str) -> Option<usize> {
    let marker = if line.starts_with(['-', '*', '+']) {
        1
    } else {
        let digits = line.chars().take_while(char::is_ascii_digit).count();
        let closes = line[digits..].starts_with(['.', ')']);
        if digits == 0 || digits > MAX_MARKER_DIGITS || !closes { return None } else { digits + 1 }
    };
    let spaces = line[marker..].chars().take_while(|c| *c == ' ').count();
    (1..=MAX_MARKER_SPACES).contains(&spaces).then_some(marker + spaces).or((spaces > MAX_MARKER_SPACES).then_some(marker + 1))
}
