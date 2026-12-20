//! The C# `LanguageFrontend`: blank the directives, parse with tree-sitter, shape the tree,
//! report a broken file once.

use super::builder::{B, is_comment, is_leaf_kind};
use super::names;
use super::node::{Comment, J, convert, place, r};
use super::preprocess::prepare;
use crate::infrastructure::source::{Budget, Shaped, Src, counted};
use tree_sitter::{Node, Parser, Tree};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, FindingDetail, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_api::domain::port::{LanguageFrontend, NodeCount, ParseResult};

/// The words of the constraint `allows ref struct`.
const ALLOWS_REF_STRUCT_WORDS: usize = 3;

/// The rule id of every syntax finding.
pub const SYNTAX_RULE_ID: &str = "syntax";

/// The message of the one finding a file with syntax errors gets.
const SYNTAX_MESSAGE: &str = "syntax error";

/// Parses C# with tree-sitter-c-sharp and rebuilds the `CSharpParser.g4` tree.
///
/// A file whose tree-sitter tree has an `ERROR` or `MISSING` node gets one syntax finding and an
/// empty tree, so no rule runs on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct CSharpFrontend;

impl CSharpFrontend {
    /// The shaped tree of `text`, or the place of the first syntax error.
    ///
    /// # Errors
    /// Returns the 1-based line and column of the first `ERROR` or `MISSING` node.
    pub fn shape_text(text: &str) -> Result<SyntaxNode, (usize, usize)> {
        let shaped = Self::shape_within(text, u64::MAX, false)?;
        Ok(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("prog", Span::NOWHERE)))
    }

    /// The shaped tree of `text`, or none when it has more than `max_nodes` nodes: the builder
    /// stops there and drops what it built.
    fn shape_within(text: &str, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
        let prepared = prepare(text);
        // tree-sitter lexers stop at a NUL byte; U+0001 lexes the same inside strings and comments.
        let parsed = prepared.text.replace('\0', "\u{1}");
        let tree = parse_tree(&parsed).ok_or((1, 1))?;
        let root = tree.root_node();
        if let Some(error) = first_error(root) {
            return Err(position(error, text));
        }
        let src = Src::within(text, Budget::of(max_nodes, counting));
        let mut leaves = Vec::new();
        let mut comments = Vec::new();
        collect(root, &mut leaves, &mut comments);
        let b = B {
            src: &src,
            leaves,
            split: std::cell::RefCell::default(),
            spliced: std::cell::RefCell::default(),
        };
        let mut hidden: Vec<Comment> = comments
            .iter()
            .chain(&prepared.comments)
            .map(|&(s, e)| b.comment(s, line_end(text, s, e), "comment"))
            .chain(prepared.skipped.iter().map(|&(s, e)| b.comment(s, e, "skipped")))
            .collect();
        hidden.sort_by_key(|c| c.start);
        let unit = b.compilation_unit(root);
        let program = r(&src, "prog", vec![unit, J::T(b.eof())]);
        src.budget.spend(hidden.len() as u64);
        let placed = place(program, &mut hidden.into_iter(), &mut None);
        drop(tree);
        if counting || src.budget.exceeded() {
            return Ok((None, src.budget.made()));
        }
        Ok((Some(convert(&placed, &src)), src.budget.made()))
    }
}

fn collect(node: Node, leaves: &mut Vec<(usize, usize)>, comments: &mut Vec<(usize, usize)>) {
    if is_comment(node) {
        comments.push((node.start_byte(), node.end_byte()));
        return;
    }
    if node.is_missing() {
        return;
    }
    if is_leaf_kind(node.kind()) || node.child_count() == 0 {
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

/// The tree of `text`; a file that does not parse is parsed again with the C# 13 `allows ref
/// struct` anti-constraint and the contextual keywords used as names rewritten to forms
/// tree-sitter accepts, and the retry replaces the first tree when it has no error or its first
/// error comes later in the file.
fn parse_tree(text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_c_sharp::LANGUAGE.into()).ok()?;
    let tree = parser.parse(text, None)?;
    let Some(failed_at) = error_start(tree.root_node()) else {
        return Some(tree);
    };
    let Some(retried) = rewritten(text).and_then(|rewrite| parser.parse(&rewrite, None)) else {
        return Some(tree);
    };
    match error_start(retried.root_node()) {
        Some(at) if at <= failed_at => Some(tree),
        _ => Some(retried),
    }
}

/// The text with the rewrites of the constructs tree-sitter-c-sharp does not parse, or none when
/// no rewrite applies.
fn rewritten(text: &str) -> Option<String> {
    let swapped = swap_allows_ref_struct(text);
    let base = swapped.as_deref().unwrap_or(text);
    names::rename(base).or(swapped)
}

/// The byte where the first syntax error of `root` is reported, or none for a clean tree.
fn error_start(root: Node) -> Option<usize> {
    first_error(root).map(|error| error.start_byte())
}

/// The text with each C# 13 `allows ref struct` anti-constraint joined by `_` into one
/// identifier of the same length, which tree-sitter-c-sharp 0.24 does not parse otherwise.
fn swap_allows_ref_struct(text: &str) -> Option<String> {
    let mut out = text.to_string();
    let mut found = false;
    let mut from = 0;
    while let Some(at) = text[from..].find("allows") {
        let start = from + at;
        from = start + "allows".len();
        let words: Vec<&str> = text[start..].split_whitespace().take(ALLOWS_REF_STRUCT_WORDS).collect();
        let boundary = start == 0 || !text[..start].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        if !boundary || words.len() < ALLOWS_REF_STRUCT_WORDS || words[1] != "ref" || !words[2].starts_with("struct") {
            continue;
        }
        let end = start + text[start..].find("struct").unwrap_or(0) + "struct".len();
        let joined: String = text[start..end]
            .chars()
            .map(|c| if c.is_whitespace() { '_' } else { c })
            .collect();
        out.replace_range(start..end, &joined);
        found = true;
    }
    found.then_some(out)
}

/// The end of a comment: the lexer's line comment stops before a carriage return.
fn line_end(text: &str, start: usize, end: usize) -> usize {
    let body = &text[start..end];
    if body.starts_with("//") {
        start + body.trim_end_matches('\r').len()
    } else {
        end
    }
}

/// The node where the first syntax error is reported.
///
/// That is the first `ERROR` or `MISSING` node in tree order. A `MISSING` node sits where the
/// parser expected the token. An `ERROR` node starts at the first token it skipped, which is the
/// token the parser could not accept when the error is tight; when the parser recovered a
/// well-formed prefix inside the error (a named node before a nested error), the error only wraps
/// that prefix, so the first nested error is the place of the token it could not accept.
fn first_error(node: Node) -> Option<Node> {
    if !node.has_error() {
        return None;
    }
    if node.is_missing() {
        return Some(node);
    }
    if node.is_error() {
        return Some(nested_after_prefix(node).unwrap_or(node));
    }
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .collect::<Vec<_>>()
        .into_iter()
        .find_map(first_error)
}

/// The first nested `ERROR` or `MISSING` child of an `ERROR` that wraps a recovered prefix.
fn nested_after_prefix(error: Node) -> Option<Node> {
    let mut cursor = error.walk();
    let mut prefix = false;
    for child in error.children(&mut cursor) {
        if child.is_error() || child.is_missing() {
            return prefix.then_some(child);
        }
        prefix |= child.is_named() && !child.is_extra();
    }
    None
}

fn position(node: Node, text: &str) -> (usize, usize) {
    let start = node.start_position();
    let line = text.split('\n').nth(start.row).unwrap_or("");
    let before = line.get(..start.column.min(line.len())).unwrap_or("");
    (start.row + 1, before.chars().count() + 1)
}

impl LanguageFrontend for CSharpFrontend {
    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        counted(Self::shape_within(unit.text(), max_nodes, true), max_nodes)
    }

    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        match Self::shape_text(unit.text()) {
            Ok(tree) => ParseResult {
                tree,
                diagnostics: Vec::new(),
            },
            Err((line, column)) => ParseResult {
                tree: SyntaxNode::leaf("prog", Span::NOWHERE),
                diagnostics: syntax_finding(unit.path(), line, column)
                    .into_iter()
                    .collect(),
            },
        }
    }
}

fn syntax_finding(path: &str, line: usize, column: usize) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: SYNTAX_RULE_ID.to_string(),
        severity: AnalysisSeverity::Error,
        message: SYNTAX_MESSAGE.to_string(),
    };
    AnalysisFinding::new(detail, Some(path.to_string()), Some((line, column))).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    const LIMIT: u64 = 100;

    fn dense() -> String {
        format!("class A {{ void M() {{ {} }} }}", "F(new[] {{1, 2}}); /* c */ // d\n".repeat(300))
    }

    fn unit(text: &str) -> SourceUnit {
        SourceUnit::new("Dense.cs", AnalysisLanguage::CSharp, text).expect("unit")
    }

    #[test]
    fn the_builder_stops_making_nodes_at_the_limit_of_a_dense_file() {
        let text = dense();
        let all = CSharpFrontend::shape_text(&text).expect("shapes").node_count();
        let (tree, built) = CSharpFrontend::shape_within(&text, LIMIT, false).expect("shapes");
        assert!(all > 10 * LIMIT, "the file is dense: {all} nodes");
        assert!(tree.is_none());
        assert!(built > LIMIT && built <= LIMIT + 20, "the count stopped at {built}");
    }

    #[test]
    fn a_file_within_the_limit_is_counted_exactly_and_one_over_it_is_over() {
        let text = dense();
        let all = CSharpFrontend::shape_text(&text).expect("shapes").node_count();
        assert_eq!(CSharpFrontend.count_nodes(&unit(&text), all), NodeCount::Within(all));
        assert_eq!(CSharpFrontend.count_nodes(&unit(&text), all - 1), NodeCount::Over);
    }
}
