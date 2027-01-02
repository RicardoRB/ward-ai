//! The C# `LanguageFrontend`: blank the directives, parse with tree-sitter, shape the tree,
//! report a broken file once.

use super::builder::{B, is_comment, is_leaf_kind};
use super::recovery;
use super::node::{Comment, J, r};
use super::preprocess::{Prepared, prepare, prepare_with};
use tree_sitter::{Node, Tree};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, NodeCount, ParseResult};
use ward_frontend_core::infrastructure::rebuilt::{finished, on_token, place_comments};
use ward_frontend_core::infrastructure::syntax_error::{parse_result, position_at};
use ward_frontend_core::infrastructure::measure::{CSHARP, Measured, measure};
use ward_frontend_core::infrastructure::source::{Budget, Shaped, Src};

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

    /// The text that a build that defines `symbols` compiles: every directive and every branch it
    /// leaves out is blank.
    #[must_use]
    pub fn compiled_text(text: &str, symbols: &[String]) -> String {
        prepare_with(text, symbols).text
    }

    /// [`Self::shape_text`] for a build that defines `symbols`: the branches that `#if` selects
    /// with them are the ones parsed.
    ///
    /// # Errors
    /// Returns the 1-based line and column of the first token the parser could not accept.
    pub fn shape_with_symbols(text: &str, symbols: &[String]) -> Result<SyntaxNode, (usize, usize)> {
        let shaped = Self::shape_prepared(text, &prepare_with(text, symbols), u64::MAX, false)?;
        Ok(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("prog", Span::NOWHERE)))
    }

    /// The shaped tree of `text`, or none when it has more than `max_nodes` nodes: the builder
    /// stops there and drops what it built.
    fn shape_within(text: &str, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
        Self::shape_prepared(text, &prepare(text), max_nodes, counting)
    }

    fn shape_prepared(text: &str, prepared: &Prepared, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
        // tree-sitter lexers stop at a NUL byte; U+0001 lexes the same inside strings and comments.
        let parsed = prepared.text.replace('\0', "\u{1}");
        let tree = parse_tree(parsed).map_err(|at| position_at(text, at))?;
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
            unbroken: std::cell::RefCell::default(),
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

/// The tree of `text`, or the byte of the first token the parser could not accept.
fn parse_tree(text: String) -> Result<Tree, usize> {
    let repaired = recovery::parse(text).ok_or(0_usize)?;
    repaired.failure.map_or(Ok(repaired.tree), |failure| Err(failure.rejected))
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

impl CSharpFrontend {
    /// The node count of `text`, read piece by piece.
    pub(crate) fn measured(text: &str, max_nodes: u64) -> Measured {
        measure(text, max_nodes, &CSHARP, |piece, max| Self::shape_within(piece, max, true))
    }
}

impl LanguageFrontend for CSharpFrontend {
    fn count_nodes(&self, unit: &SourceUnit, max_nodes: u64) -> NodeCount {
        Self::measured(unit.text(), max_nodes).count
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
