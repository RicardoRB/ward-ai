//! The Java `LanguageFrontend`: parse with tree-sitter, shape the tree, report a broken file once.

use super::builder::B;
use super::node::{Comment, convert, place};
use super::switch::{blank_case_finals, blank_component_finals};
use super::varargs;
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

/// Parses Java with tree-sitter-java and rebuilds the `JavaParser.g4` tree.
///
/// A file whose tree-sitter tree has an `ERROR` or `MISSING` node gets one syntax finding and an
/// empty tree, so no rule runs on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaFrontend;

impl JavaFrontend {
    /// The shaped tree of `text`, or the place of the first syntax error.
    ///
    /// # Errors
    /// Returns the 1-based line and column of the first `ERROR` or `MISSING` node.
    pub fn shape_text(text: &str) -> Result<SyntaxNode, (usize, usize)> {
        let shaped = Self::shape_within(text, u64::MAX, false)?;
        Ok(shaped.0.unwrap_or_else(|| SyntaxNode::leaf("compilationunit", Span::NOWHERE)))
    }

    /// The shaped tree of `text`, or none when it has more than `max_nodes` nodes: the builder
    /// stops there and drops what it built.
    fn shape_within(text: &str, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
        match shape_source(text, max_nodes, counting) {
            Ok(tree) => Ok(tree),
            Err(error) => {
                let Some(swapped) = varargs::swap(text) else {
                    return Err(error);
                };
                let mut shaped = shape_source(&swapped.text, max_nodes, counting).map_err(|_| error)?;
                if let Some(tree) = shaped.0.as_mut() {
                    swapped.restore(tree, text);
                }
                Ok(shaped)
            }
        }
    }
}

/// The shaped tree of `text`.
fn shape_source(text: &str, max_nodes: u64, counting: bool) -> Result<Shaped, (usize, usize)> {
    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .is_err()
    {
        return Err((1, 1));
    }
    // tree-sitter lexers stop at a NUL byte; U+0001 lexes the same inside strings and comments.
    let (mut parsed, mut case_finals) = blank_case_finals(&text.replace('\0', "\u{1}"));
    let Some(mut tree) = parser.parse(&parsed, None) else {
        return Err((1, 1));
    };
    // `final` on a record pattern component is a syntax error to this grammar: clear it and parse
    // again, until the errors name no more.
    while tree.root_node().has_error() {
        let (cleared, finals) = blank_component_finals(&parsed, tree.root_node());
        if finals.is_empty() {
            break;
        }
        parsed = cleared;
        case_finals.extend(finals);
        tree = parser.parse(&parsed, None).ok_or((1, 1))?;
    }
    let root = tree.root_node();
    if let Some(error) = first_error(root) {
        return Err(position(error, text));
    }
    let src = Src::within(text, Budget::of(max_nodes, counting));
    let shaped = shape(root, &src, case_finals);
    drop(tree);
    if counting || src.budget.exceeded() {
        return Ok((None, src.budget.made()));
    }
    Ok((Some(convert(&shaped, &src)), src.budget.made()))
}

fn shape(root: Node, src: &Src, case_finals: Vec<(usize, usize)>) -> super::node::J {
    let mut leaves = Vec::new();
    let mut comments = Vec::new();
    collect(root, &mut leaves, &mut comments);
    let b = B { src, leaves, case_finals };
    let tree = b.program(root);
    let comments: Vec<Comment> = comments.iter().map(|&(s, e)| b.comment(s, e)).collect();
    src.budget.spend(comments.len() as u64);
    place(tree, &mut comments.into_iter(), &mut None)
}

fn is_comment(node: Node) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment")
}

fn collect(node: Node, leaves: &mut Vec<(usize, usize)>, comments: &mut Vec<(usize, usize)>) {
    if is_comment(node) {
        comments.push((node.start_byte(), node.end_byte()));
        return;
    }
    if node.is_missing() {
        return;
    }
    if node.kind() == "string_literal" || node.child_count() == 0 {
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

/// The first `ERROR` or `MISSING` node under `node` that is a real syntax error.
///
/// tree-sitter-java 0.23.5 predates two newer constructs and reports an `ERROR` for each, which the
/// shape pass reads: `super(x);` after other statements of a constructor (JEP 513),
/// `import module m;`, and several patterns in one `case` label (`case A _, B _ ->`, Java 22).
fn first_error(node: Node) -> Option<Node> {
    if !node.has_error() {
        return None;
    }
    if (node.is_error() && !known_gap(node)) || node.is_missing() {
        return Some(node);
    }
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .collect::<Vec<_>>()
        .into_iter()
        .filter(|child| !(child.is_error() && known_gap(*child)))
        .find_map(first_error)
}

fn known_gap(error: Node) -> bool {
    constructor_call_gap(error) || module_import_gap(error) || super::switch::case_patterns_gap(error)
}

fn constructor_call_gap(error: Node) -> bool {
    let call = error.child_count() == 1
        && error
            .child(0)
            .is_some_and(|only| matches!(only.kind(), "super" | "this"));
    call && error.next_named_sibling().is_some_and(|next| {
        next.kind() == "expression_statement"
            && next
                .child(0)
                .is_some_and(|first| first.kind() == "parenthesized_expression")
    })
}

fn module_import_gap(error: Node) -> bool {
    error
        .parent()
        .is_some_and(|parent| parent.kind() == "scoped_identifier")
        && error.child_count() == 1
        && error
        .child(0)
        .is_some_and(|only| only.kind() == "identifier")
}

fn position(node: Node, text: &str) -> (usize, usize) {
    let start = node.start_position();
    let line = text.split('\n').nth(start.row).unwrap_or("");
    let before = line.get(..start.column.min(line.len())).unwrap_or("");
    (start.row + 1, before.chars().count() + 1)
}

impl LanguageFrontend for JavaFrontend {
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
                tree: SyntaxNode::leaf("compilationunit", Span::NOWHERE),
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
        format!("class A {{ void m() {{ {} }} }}", "f(new int[] {{1, 2}}); /* c */ // d\n".repeat(300))
    }

    fn unit(text: &str) -> SourceUnit {
        SourceUnit::new("Dense.java", AnalysisLanguage::Java, text).expect("unit")
    }

    #[test]
    fn the_builder_stops_making_nodes_at_the_limit_of_a_dense_file() {
        let text = dense();
        let all = JavaFrontend::shape_text(&text).expect("shapes").node_count();
        let (tree, built) = JavaFrontend::shape_within(&text, LIMIT, false).expect("shapes");
        assert!(all > 10 * LIMIT, "the file is dense: {all} nodes");
        assert!(tree.is_none());
        assert!(built > LIMIT && built <= LIMIT + 20, "the count stopped at {built}");
    }

    #[test]
    fn a_file_within_the_limit_is_counted_exactly_and_one_over_it_is_over() {
        let text = dense();
        let all = JavaFrontend::shape_text(&text).expect("shapes").node_count();
        assert_eq!(JavaFrontend.count_nodes(&unit(&text), all), NodeCount::Within(all));
        assert_eq!(JavaFrontend.count_nodes(&unit(&text), all - 1), NodeCount::Over);
    }
}
