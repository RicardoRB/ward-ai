//! The C# `LanguageFrontend`: blank the directives, parse with tree-sitter, shape the tree,
//! report a broken file once.

use super::builder::{B, is_comment, is_leaf_kind};
use super::names;
use super::newer;
use super::rejected::rejected_at;
use super::node::{Comment, J, r};
use super::preprocess::prepare;
use tree_sitter::{Node, Parser, Tree};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, NodeCount, ParseResult};
use crate::infrastructure::rebuilt::{finished, on_token, place_comments};
use crate::infrastructure::syntax_error::{parse_result, position_at};
use crate::infrastructure::source::{Budget, Shaped, Src, counted};

/// The words of the constraint `allows ref struct`.
const ALLOWS_REF_STRUCT_WORDS: usize = 3;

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
    /// Returns the 1-based line and column of the first token the parser could not accept.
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
        let tree = parse_tree(&parsed).map_err(|at| position_at(text, at))?;
        let root = tree.root_node();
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
        let program = r(&src, "prog", vec![unit, J::T(b.src.eof())]);
        let placed = place_comments(&src, program, hidden);
        drop(tree);
        Ok(finished(&placed, &src, counting, on_token))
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

/// The tree of `text`, or the byte of the first token the parser could not accept. A file that does
/// not parse is parsed again with the C# 13 `allows ref struct` anti-constraint, the contextual
/// keywords used as names, C# 15 unions and arrays of tuple types rewritten to forms tree-sitter
/// accepts, and the retry replaces the first result when it has no error or fails later in the file.
fn parse_tree(text: &str) -> Result<Tree, usize> {
    let mut parser = Parser::new();
    if parser.set_language(&tree_sitter_c_sharp::LANGUAGE.into()).is_err() {
        return Err(0);
    }
    let tree = parser.parse(text, None).ok_or(0_usize)?;
    if !tree.root_node().has_error() {
        return Ok(with_misread_unions(&mut parser, text, tree));
    }
    let failed_at = rejected_at(&mut parser, text);
    let Some(rewrite) = rewritten(text, &tree) else { return Err(failed_at) };
    let retried = parser.parse(&rewrite, None).ok_or(failed_at)?;
    if !retried.root_node().has_error() {
        return Ok(retried);
    }
    Err(rejected_at(&mut parser, &rewrite).max(failed_at))
}

/// The tree of a file that parsed. tree-sitter reads a union whose cases are plain names as a
/// method without a parameter type, which is not C#, so such a file is parsed again as rewritten.
fn with_misread_unions(parser: &mut Parser, text: &str, tree: Tree) -> Tree {
    if !text.contains("union") {
        return tree;
    }
    newer::rewrite(text, &tokens(&tree))
        .and_then(|rewrite| parser.parse(rewrite, None))
        .filter(|retried| !retried.root_node().has_error())
        .unwrap_or(tree)
}

fn tokens(tree: &Tree) -> Vec<(usize, usize)> {
    let mut leaves = Vec::new();
    collect(tree.root_node(), &mut leaves, &mut Vec::new());
    leaves
}

/// The text with the rewrites of the constructs tree-sitter-c-sharp does not parse, or none when
/// no rewrite applies. `tree` is what the parser made of `text`.
fn rewritten(text: &str, tree: &Tree) -> Option<String> {
    let swapped = swap_allows_ref_struct(text);
    let base = swapped.as_deref().unwrap_or(text);
    let newer = newer::rewrite(base, &tokens(tree)).or(swapped);
    names::rename(newer.as_deref().unwrap_or(text)).or(newer)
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

impl LanguageFrontend for CSharpFrontend {
    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        counted(Self::shape_within(unit.text(), max_nodes, true), max_nodes)
    }

    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        parse_result(unit.path(), "prog", Self::shape_text(unit.text()))
    }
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
