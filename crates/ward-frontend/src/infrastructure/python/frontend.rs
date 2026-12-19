//! The Python `LanguageFrontend`: parse with tree-sitter, shape the tree, report a broken file once.

use super::builder::B;
use super::layout::{layout, leaves};
use super::tree::convert;
use crate::infrastructure::source::{Budget, Shaped, Src, counted};
use tree_sitter::{Node, Parser};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, FindingDetail, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_api::domain::port::{LanguageFrontend, NodeCount, ParseResult};

/// The rule id of every syntax finding.
pub const SYNTAX_RULE_ID: &str = "syntax";

/// The message of the one finding a file with syntax errors gets.
const SYNTAX_MESSAGE: &str = "syntax error";

/// Parses Python with tree-sitter-python and rebuilds the `Python3Parser.g4` tree.
///
/// A file whose tree-sitter tree has an `ERROR` or `MISSING` node gets one syntax finding and an
/// empty tree, so no rule runs on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct PythonFrontend;

impl PythonFrontend {
    /// The shaped tree of `text`, or the place of the first syntax error.
    ///
    /// # Errors
    /// Returns the 1-based line and column of the first `ERROR` or `MISSING` node.
    pub fn shape_text(text: &str) -> Result<SyntaxNode, (usize, usize)> {
        let shaped = Self::shape_within(text, u64::MAX, false)?;
        Ok(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("file_input", Span::NOWHERE)))
    }

    /// The shaped tree of `text`, or none when it has more than `max_nodes` nodes: the
    /// builder stops there and drops what it built.
    fn shape_within(text: &str, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
        let mut parser = Parser::new();
        if parser
            .set_language(&tree_sitter_python::LANGUAGE.into())
            .is_err()
        {
            return Err((1, 1));
        }
        // tree-sitter lexers stop at a NUL byte; U+0001 lexes the same inside strings and comments.
        let parsed = text.replace('\0', "\u{1}");
        let Some(tree) = parser.parse(&parsed, None) else {
            return Err((1, 1));
        };
        let root = tree.root_node();
        if root.has_error() {
            return Err(first_error(root, text));
        }
        let src = Src::within(text, Budget::of(max_nodes, counting));
        let layout = layout(&src, &leaves(root));
        let shaped = B { src: &src, layout }.file_input(root);
        drop(tree);
        if counting || src.budget.exceeded() {
            return Ok((None, src.budget.made()));
        }
        Ok((Some(convert(&shaped, &src)), src.budget.made()))
    }
}

/// The place of the first `ERROR` or `MISSING` node under `node`.
fn first_error(node: Node, text: &str) -> (usize, usize) {
    let mut cursor = node.walk();
    let mut pending = vec![node];
    while let Some(next) = pending.pop() {
        if next.is_error() || next.is_missing() {
            return position(next, text);
        }
        pending.extend(
            next.children(&mut cursor)
                .filter(Node::has_error)
                .collect::<Vec<_>>()
                .into_iter()
                .rev(),
        );
    }
    position(node, text)
}

fn position(node: Node, text: &str) -> (usize, usize) {
    let start = node.start_position();
    let line = text.split('\n').nth(start.row).unwrap_or("");
    let before = line.get(..start.column.min(line.len())).unwrap_or("");
    (start.row + 1, before.chars().count() + 1)
}

impl LanguageFrontend for PythonFrontend {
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
                tree: SyntaxNode::leaf("file_input", Span::NOWHERE),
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
        "x=[1,2]  # c\n".repeat(300)
    }

    fn unit(text: &str) -> SourceUnit {
        SourceUnit::new("dense.py", AnalysisLanguage::Python, text).expect("unit")
    }

    #[test]
    fn the_builder_stops_making_nodes_at_the_limit_of_a_dense_file() {
        let text = dense();
        let all = PythonFrontend::shape_text(&text).expect("shapes").node_count();
        let (tree, built) = PythonFrontend::shape_within(&text, LIMIT, false).expect("shapes");
        assert!(all > 10 * LIMIT, "the file is dense: {all} nodes");
        assert!(tree.is_none());
        assert!(built > LIMIT && built <= LIMIT + 20, "the count stopped at {built}");
    }

    #[test]
    fn a_file_within_the_limit_is_counted_exactly_and_one_over_it_is_over() {
        let text = dense();
        let all = PythonFrontend::shape_text(&text).expect("shapes").node_count();
        assert_eq!(PythonFrontend.count_nodes(&unit(&text), all), NodeCount::Within(all));
        assert_eq!(PythonFrontend.count_nodes(&unit(&text), all - 1), NodeCount::Over);
    }
}
