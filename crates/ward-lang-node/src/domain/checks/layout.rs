//! The checks of how a file is laid out: its line endings, its comments after code, a missing
//! trailing comma of a multi-line array and a module that imports itself.

use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, RuleCheck, leaf_text, leaves, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The spans a finder reports for a file.
pub type Finder = fn(&SyntaxNode, &SourceUnit) -> Vec<Span>;

/// Reports each span its finder returns, with one message.
#[derive(Debug, Clone)]
pub struct SpanCheck {
    find: Finder,
    message: String,
}

impl SpanCheck {
    /// A check that reports what `find` returns.
    #[must_use]
    pub const fn new(find: Finder, message: String) -> Self {
        Self { find, message }
    }
}

impl RuleCheck for SpanCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.find)(root, unit)
            .into_iter()
            .map(|span| RuleMatch::at(span, self.message.clone()))
            .collect()
    }
}

fn point(line: usize, column: usize, offset: usize) -> Option<Span> {
    Span::new(line, column, line, column, offset, offset).ok()
}

/// A file whose last line has no line ending.
#[must_use]
pub fn newline_at_end_of_file(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let source = unit.text();
    if source.is_empty() || source.ends_with(['\n', '\r']) {
        return Vec::new();
    }
    let line = source.matches('\n').count() + 1;
    let last = source.rsplit('\n').next().unwrap_or_default();
    point(line, last.chars().count() + 1, source.chars().count()).into_iter().collect()
}

/// The first line that ends with a carriage return before its line feed.
#[must_use]
pub fn line_ending(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let source = unit.text();
    let Some(position) = source.find("\r\n") else {
        return Vec::new();
    };
    let before = &source[..position];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or_default().chars().count() + 1;
    point(line, column, before.chars().count()).into_iter().collect()
}

/// The prefixes of a comment that a tool reads, which belongs on the line it is about.
const DIRECTIVES: [&str; 9] = [
    "eslint-",
    "istanbul ",
    "c8 ",
    "prettier-ignore",
    "biome-ignore",
    "@ts-",
    "#region",
    "#endregion",
    "webpackChunkName",
];

fn comment_body(comment: &SyntaxNode) -> String {
    let written = leaf_text(comment);
    let body = written.strip_prefix("//").map_or_else(
        || written.trim_start_matches("/*").trim_end_matches("*/"),
        |rest| rest,
    );
    body.trim().to_owned()
}

/// A comment that follows code on its first line and has no code after it on its last line.
#[must_use]
pub fn trailing_comment(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    let mut first_start: BTreeMap<usize, usize> = BTreeMap::new();
    let mut last_end: BTreeMap<usize, usize> = BTreeMap::new();
    for token in leaves(root) {
        first_start
            .entry(token.span.start_line())
            .and_modify(|offset| *offset = (*offset).min(token.span.start_offset()))
            .or_insert(token.span.start_offset());
        last_end
            .entry(token.span.end_line())
            .and_modify(|offset| *offset = (*offset).max(token.span.end_offset()))
            .or_insert(token.span.end_offset());
    }
    visits(root, &|kind| kind == COMMENT_KIND)
        .into_iter()
        .map(|visit| visit.node)
        .filter(|comment| {
            let after_code = last_end
                .get(&comment.span.start_line())
                .is_some_and(|end| *end <= comment.span.start_offset());
            let before_code = first_start
                .get(&comment.span.end_line())
                .is_some_and(|start| *start >= comment.span.end_offset());
            after_code && !before_code
        })
        .filter(|comment| {
            let body = comment_body(comment);
            !DIRECTIVES.iter().any(|directive| body.starts_with(directive))
        })
        .map(|comment| comment.span)
        .collect()
}

/// The last element of an array literal that closes on a later line than the element ends, with
/// no comma after it.
#[must_use]
pub fn array_trailing_comma(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| kind == "arrayLiteral")
        .into_iter()
        .filter_map(|visit| missing_comma(visit.node))
        .collect()
}

fn missing_comma(literal: &SyntaxNode) -> Option<Span> {
    let closing = literal.children.last().filter(|part| part.kind == "']'")?;
    let list = literal.children.iter().find(|part| part.kind == "elementList")?;
    let tokens = leaves(list);
    let last = tokens.last()?;
    let element = list.children.iter().rfind(|part| part.kind == "arrayElement")?;
    let trailing = leaf_text(last) == ",";
    (!trailing && closing.span.start_line() > element.span.end_line()).then_some(element.span)
}

fn quoted(literal: &str) -> Option<&str> {
    let inner = literal.strip_prefix(['"', '\''])?;
    inner.strip_suffix(['"', '\''])
}

fn normalized(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other.to_owned()),
        }
    }
    parts
}

fn without_extension(name: &str) -> &str {
    for extension in [".d.ts", ".tsx", ".jsx", ".mjs", ".cjs", ".mts", ".cts", ".ts", ".js"] {
        if let Some(stem) = name.strip_suffix(extension) {
            return stem;
        }
    }
    name
}

/// The module specifiers of imports and re-exports that name the file itself.
#[must_use]
pub fn self_import(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let own = normalized(without_extension(unit.path()));
    let own_directory = own.split_last().map(|(_, rest)| rest.to_vec()).unwrap_or_default();
    let index = own.last().is_some_and(|name| name == "index");
    visits(root, &|kind| kind == "StringLiteral")
        .into_iter()
        .filter(|visit| {
            visit
                .parent()
                .is_some_and(|parent| matches!(parent.kind.as_str(), "importFrom" | "importFromBlock" | "exportFromBlock"))
        })
        .filter(|visit| {
            let Some(specifier) = quoted(leaf_text(visit.node)).filter(|s| s.starts_with('.')) else {
                return false;
            };
            let target = normalized(&format!("{}/{}", own_directory.join("/"), without_extension(specifier)));
            target == own || index && target == own_directory
        })
        .map(|visit| visit.node.span)
        .collect()
}

/// The name of the file without its folder and extension.
fn stem(path: &str) -> &str {
    without_extension(path.rsplit('/').next().unwrap_or(path))
}

/// An import of `next/document` in a file that is not the custom document of the application.
#[must_use]
pub fn document_import_outside_document(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    if stem(unit.path()) == "_document" {
        return Vec::new();
    }
    visits(root, &|kind| kind == "importStatement")
        .into_iter()
        .flat_map(|visit| {
            visits(visit.node, &|kind| kind == "StringLiteral")
                .into_iter()
                .filter(|literal| quoted(leaf_text(literal.node)) == Some("next/document"))
                .map(|literal| literal.node.span)
                .collect::<Vec<_>>()
        })
        .collect()
}
