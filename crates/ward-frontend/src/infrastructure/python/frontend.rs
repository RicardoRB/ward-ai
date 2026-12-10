//! The Python `LanguageFrontend`: parse with tree-sitter, shape the tree, report a broken file once.

use super::builder::B;
use super::layout::{layout, leaves};
use super::tree::convert;
use crate::infrastructure::source::Src;
use tree_sitter::{Node, Parser};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, FindingDetail, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult};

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
        let src = Src::new(text);
        let layout = layout(&src, &leaves(root));
        let shaped = B { src: &src, layout }.file_input(root);
        Ok(convert(&shaped, &src))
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
