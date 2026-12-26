//! Blank lines between a header and its docstring, and after the docstring.
use super::docstring::docstring;
use super::helpers::of_kinds;
use super::support::Hit;
use super::statement_readers::is_token;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

fn line_text<'a>(lines: &[&'a str], number: usize) -> &'a str {
    number.checked_sub(1).and_then(|at| lines.get(at)).copied().unwrap_or_default()
}

fn indentation(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The lines of the file, and the functions or classes with their docstring.
fn documented<'t>(root: &'t SyntaxNode, kind: &str) -> Vec<(&'t SyntaxNode, &'t SyntaxNode)> {
    of_kinds(root, &[kind]).into_iter().filter_map(|visit| Some((visit.node, docstring(visit.node)?))).collect()
}

/// The count of blank lines between the `:` that ends a header and the docstring below it, when
/// every line between them is blank.
fn blank_lines_before(scope: &SyntaxNode, string: &SyntaxNode, lines: &[&str]) -> usize {
    let Some(colon) = scope.children.iter().find(|c| is_token(c, ":")) else { return 0 };
    let (from, to) = (colon.span.end_line() + 1, string.span.start_line());
    if from >= to || !(from..to).all(|number| line_text(lines, number).trim().is_empty()) {
        return 0;
    }
    to - from
}

fn before_docstrings(root: &SyntaxNode, unit: &SourceUnit, kind: &str) -> Vec<Hit> {
    let lines: Vec<&str> = unit.text().split('\n').collect();
    documented(root, kind)
        .into_iter()
        .filter(|(scope, string)| blank_lines_before(scope, string, &lines) > 0)
        .map(|(_, string)| Hit::at(string.span))
        .collect()
}

/// The blank lines after a docstring and the first line that follows them, when that line is
/// still in the body of the scope.
fn blank_lines_after<'a>(string: &SyntaxNode, lines: &[&'a str]) -> Option<(usize, &'a str)> {
    let body = indentation(line_text(lines, string.span.start_line()));
    // The span of a multi-line string token ends on its first line, so the last line is counted from the text.
    let mut number = string.span.start_line() + text(string).matches('\n').count() + 1;
    let mut blank = 0;
    while number <= lines.len() && line_text(lines, number).trim().is_empty() {
        blank += 1;
        number += 1;
    }
    let next = line_text(lines, number);
    (number <= lines.len() && indentation(next) >= body).then_some((blank, next))
}

fn opens_scope(line: &str) -> bool {
    let word = line.trim_start();
    ["def ", "class ", "async def ", "@"].iter().any(|opener| word.starts_with(opener))
}

/// A blank line between a function header and its docstring.
#[must_use]
pub fn blank_line_before_function(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    before_docstrings(root, unit, "funcdef")
}

/// A blank line between a class header and its docstring.
#[must_use]
pub fn blank_line_before_class(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    before_docstrings(root, unit, "classdef")
}

/// A class docstring that follows its header without a blank line.
#[must_use]
pub fn incorrect_blank_line_before_class(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    documented(root, "classdef")
        .into_iter()
        .filter(|(scope, string)| scope.children.iter().find(|c| is_token(c, ":")).is_some_and(|colon| colon.span.end_line() + 1 == string.span.start_line()))
        .map(|(_, string)| Hit::at(string.span))
        .collect()
}

/// A blank line after a function docstring, before code that is not a nested definition.
#[must_use]
pub fn blank_line_after_function(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let lines: Vec<&str> = unit.text().split('\n').collect();
    documented(root, "funcdef")
        .into_iter()
        .filter(|(_, string)| blank_lines_after(string, &lines).is_some_and(|(blank, next)| blank > 0 && !opens_scope(next)))
        .map(|(_, string)| Hit::at(string.span))
        .collect()
}

/// A class docstring that is followed by code without a blank line.
#[must_use]
pub fn incorrect_blank_line_after_class(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let lines: Vec<&str> = unit.text().split('\n').collect();
    documented(root, "classdef")
        .into_iter()
        .filter(|(_, string)| blank_lines_after(string, &lines).is_some_and(|(blank, _)| blank == 0))
        .map(|(_, string)| Hit::at(string.span))
        .collect()
}
