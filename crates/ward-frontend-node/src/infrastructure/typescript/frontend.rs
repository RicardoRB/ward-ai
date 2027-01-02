//! The TypeScript and JavaScript `LanguageFrontend`s: parse with tree-sitter, shape the tree,
//! report a broken file once.

use super::builder::{B, Dialect};
use super::flow;
use super::node::Comment;
use super::repairs::{self, Flavor};
use ward_frontend_core::infrastructure::rebuilt::{at_start, finished, place_comments};
use ward_frontend_core::infrastructure::syntax_error::parse_result;
use ward_frontend_core::infrastructure::measure::{ECMA, Measured, measure};
use ward_frontend_core::infrastructure::source::{Budget, Shaped, Src};
use std::cell::RefCell;
use std::collections::HashSet;
use tree_sitter::Node;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, NodeCount, ParseResult};

/// Parses TypeScript with tree-sitter-typescript (TSX for `.tsx` units) and rebuilds the
/// `TypeScriptParser.g4` tree.
///
/// A file whose tree-sitter tree has an `ERROR` or `MISSING` node gets one syntax finding and an
/// empty tree, so no rule runs on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypeScriptFrontend;

/// Parses JavaScript, JSX included, with tree-sitter-javascript and rebuilds the
/// `JavaScriptParser.g4` tree.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaScriptFrontend;

impl TypeScriptFrontend {
    /// The shaped tree of `text`, or the place of the first syntax error. `jsx` selects TSX.
    ///
    /// # Errors
    /// Returns the 1-based line and column of the first `ERROR` or `MISSING` node.
    pub fn shape_text(text: &str, jsx: bool) -> Result<SyntaxNode, (usize, usize)> {
        let shaped = Self::shape_within(text, jsx, u64::MAX, false)?;
        Ok(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("program", Span::NOWHERE)))
    }

    /// The shaped tree of `text`, or none when it has more than `max_nodes` nodes: the builder
    /// stops there and drops what it built.
    fn shape_within(text: &str, jsx: bool, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
        let flavor = if jsx { Flavor::Tsx } else { Flavor::TypeScript };
        shape_with(text, flavor, max_nodes, counting)
    }
}

impl JavaScriptFrontend {
    /// The shaped tree of `text`, or the place of the first syntax error.
    ///
    /// It is read as the Java `JavaScriptSessions` reads it: a file marked `@flow` is parsed without its Flow type syntax,
    /// which keeps every position. A file without the pragma is parsed as written; only when that
    /// fails is it tried again without type syntax, and that tree is kept only if it has no syntax
    /// error.
    ///
    /// # Errors
    /// Returns the 1-based line and column of the first `ERROR` or `MISSING` node.
    pub fn shape_text(text: &str) -> Result<SyntaxNode, (usize, usize)> {
        let shaped = Self::shape_within(text, u64::MAX, false)?;
        Ok(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("program", Span::NOWHERE)))
    }

    /// The shaped tree of `text`, or none when it has more than `max_nodes` nodes.
    fn shape_within(text: &str, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
        if flow::marked(text) {
            return shape_with(&flow::strip_always(text), Flavor::JavaScript, max_nodes, counting);
        }
        let plain = shape_with(text, Flavor::JavaScript, max_nodes, counting);
        if plain.is_ok() {
            return plain;
        }
        let stripped = shape_with(&flow::strip_always(text), Flavor::JavaScript, max_nodes, counting);
        if stripped.is_ok() { stripped } else { plain }
    }
}

/// The shaped tree of `text`, parsed and repaired as `flavor`.
fn shape_with(text: &str, flavor: Flavor, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
    let repaired = repairs::parse(text, flavor)?;
    let parse_text = repaired.text.as_str();
    let dialect = match flavor {
        Flavor::JavaScript => Dialect::JavaScript,
        Flavor::TypeScript | Flavor::Tsx => Dialect::TypeScript,
    };
    let root = repaired.tree.root_node();
    let src = Src::within(text, Budget::of(max_nodes, counting));
    let mut leaves = Vec::new();
    let mut comments = Vec::new();
    collect(root, &mut leaves, &mut comments);
    comments.iter_mut().for_each(|(start, _)| *start = whole_comment(text, parse_text, *start));
    // A leaf over blanks of the source is a `;` a repair put in the parse text.
    leaves.retain(|&(s, e)| !text[s..e].trim().is_empty());
    leaves.extend(masked_words(text, parse_text));
    leaves.sort_unstable();
    hidden_spaces(text, &leaves, &mut comments);
    let b = B {
        src: &src,
        leaves,
        dialect,
        consumed: RefCell::new(HashSet::new()),
        strict_words: match dialect {
            Dialect::JavaScript => flow::strict_words(text),
            Dialect::TypeScript => HashSet::new(),
        },
    };
    let shaped = b.program(root);
    let comments: Vec<Comment> = comments.iter().map(|&(s, e)| b.comment(s, e)).collect();
    let placed = place_comments(&src, shaped, comments);
    Ok(finished(&placed, &src, counting, at_start))
}

/// The start of the comment at `start` in the original text: a repair moves the `/*` of a comment by
/// one to put a line break before it.
fn whole_comment(text: &str, parse_text: &str, start: usize) -> usize {
    let moved = |at: &usize| text.as_bytes()[*at] == b'/' && parse_text.as_bytes()[*at] == b'\n';
    start.checked_sub(1).filter(moved).unwrap_or(start)
}

/// The runs of the original text that the parse text overwrote with spaces: words a repair hid from
/// tree-sitter, which the builder still reads as tokens.
fn masked_words(text: &str, parse_text: &str) -> Vec<(usize, usize)> {
    let mut words = Vec::new();
    let mut start: Option<usize> = None;
    for (i, (a, b)) in text.bytes().zip(parse_text.bytes()).enumerate() {
        let hidden = a != b && b == b' ' && !a.is_ascii_whitespace();
        match (hidden, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                words.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        words.push((s, text.len()));
    }
    words
}

fn is_comment(node: Node) -> bool {
    matches!(node.kind(), "comment" | "html_comment")
}

fn collect(node: Node, leaves: &mut Vec<(usize, usize)>, comments: &mut Vec<(usize, usize)>) {
    if is_comment(node) {
        comments.push((node.start_byte(), node.end_byte()));
        return;
    }
    if node.is_missing() {
        return;
    }
    if matches!(node.kind(), "string" | "regex" | "jsx_text" | "number") || node.child_count() == 0
    {
        if node.end_byte() > node.start_byte() {
            leaves.push((node.start_byte(), node.end_byte()));
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect(child, leaves, comments);
    }
}

/// The runs of `WhiteSpaces` the lexers put on the hidden channel that Java's `isBlank` does not
/// call blank (a no-break space), which the tree keeps as comments.
fn hidden_spaces(text: &str, leaves: &[(usize, usize)], comments: &mut Vec<(usize, usize)>) {
    let mut taken: Vec<(usize, usize)> = leaves.iter().chain(comments.iter()).copied().collect();
    taken.sort_unstable();
    let mut gaps = Vec::new();
    let mut pos = 0;
    for &(s, e) in &taken {
        if s > pos {
            gaps.push((pos, s));
        }
        pos = pos.max(e);
    }
    gaps.push((pos, text.len()));
    for (s, e) in gaps {
        let mut run: Option<usize> = None;
        let mut has_nbsp = false;
        for (i, c) in text[s..e]
            .char_indices()
            .chain(std::iter::once((e - s, '\n')))
        {
            let space = matches!(c, '\t' | '\u{b}' | '\u{c}' | ' ' | '\u{a0}');
            match (space, run) {
                (true, None) => {
                    run = Some(s + i);
                    has_nbsp = c == '\u{a0}';
                }
                (true, Some(_)) => has_nbsp |= c == '\u{a0}',
                (false, Some(start)) => {
                    if has_nbsp {
                        comments.push((start, s + i));
                    }
                    run = None;
                }
                (false, None) => {}
            }
        }
    }
    comments.sort_unstable();
}

fn result(unit: &SourceUnit, shaped: Result<SyntaxNode, (usize, usize)>) -> ParseResult {
    parse_result(unit.path(), "program", shaped)
}

impl TypeScriptFrontend {
    /// The node count of `text`, read piece by piece.
    pub(crate) fn measured(text: &str, jsx: bool, max_nodes: u64) -> Measured {
        measure(text, max_nodes, &ECMA, |piece, max| Self::shape_within(piece, jsx, max, true))
    }
}

impl JavaScriptFrontend {
    /// The node count of `text`, read piece by piece: a piece of a file marked `@flow` is read
    /// without its type syntax, as the file is.
    pub(crate) fn measured(text: &str, max_nodes: u64) -> Measured {
        let marked = flow::marked(text);
        measure(text, max_nodes, &ECMA, |piece, max| {
            if marked {
                shape_with(&flow::strip_always(piece), Flavor::JavaScript, max, true)
            } else {
                Self::shape_within(piece, max, true)
            }
        })
    }
}

impl LanguageFrontend for TypeScriptFrontend {
    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        Self::measured(unit.text(), unit.path().ends_with(".tsx"), max_nodes).count
    }

    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        let jsx = unit.path().ends_with(".tsx");
        result(unit, Self::shape_text(unit.text(), jsx))
    }
}

impl LanguageFrontend for JavaScriptFrontend {
    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        Self::measured(unit.text(), max_nodes).count
    }

    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        result(unit, Self::shape_text(unit.text()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    const LIMIT: u64 = 100;

    fn dense() -> String {
        "const x = [1, 2]; /* c */ // d\n".repeat(300)
    }

    fn unit(path: &str, language: AnalysisLanguage, text: &str) -> SourceUnit {
        SourceUnit::new(path, language, text).expect("unit")
    }

    #[test]
    fn the_typescript_builder_stops_making_nodes_at_the_limit_of_a_dense_file() {
        let text = dense();
        let all = TypeScriptFrontend::shape_text(&text, false).expect("shapes").node_count();
        let (tree, built) = TypeScriptFrontend::shape_within(&text, false, LIMIT, false).expect("shapes");
        assert!(all > 10 * LIMIT, "the file is dense: {all} nodes");
        assert!(tree.is_none());
        assert!(built > LIMIT && built <= LIMIT + 20, "the count stopped at {built}");
    }

    #[test]
    fn the_javascript_builder_stops_making_nodes_at_the_limit_of_a_dense_file() {
        let text = dense();
        let all = JavaScriptFrontend::shape_text(&text).expect("shapes").node_count();
        let (tree, built) = JavaScriptFrontend::shape_within(&text, LIMIT, false).expect("shapes");
        assert!(all > 10 * LIMIT, "the file is dense: {all} nodes");
        assert!(tree.is_none());
        assert!(built > LIMIT && built <= LIMIT + 20, "the count stopped at {built}");
    }

    #[test]
    fn a_file_within_the_limit_is_counted_exactly_and_one_over_it_is_over() {
        let text = dense();
        let ts = TypeScriptFrontend::shape_text(&text, false).expect("shapes").node_count();
        let typescript = unit("dense.ts", AnalysisLanguage::TypeScript, &text);
        assert_eq!(TypeScriptFrontend.count_nodes(&typescript, ts), NodeCount::Within(ts));
        assert_eq!(TypeScriptFrontend.count_nodes(&typescript, ts - 1), NodeCount::Over);
        let js = JavaScriptFrontend::shape_text(&text).expect("shapes").node_count();
        let javascript = unit("dense.js", AnalysisLanguage::JavaScript, &text);
        assert_eq!(JavaScriptFrontend.count_nodes(&javascript, js), NodeCount::Within(js));
        assert_eq!(JavaScriptFrontend.count_nodes(&javascript, js - 1), NodeCount::Over);
    }
}
