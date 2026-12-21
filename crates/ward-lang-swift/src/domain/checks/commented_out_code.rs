//! `swift-commented-out-code`: three or more `//` lines in a row whose text is Swift statements.
//!
//! The comments are the comment tokens of the syntax tree, so the text of a string never counts. A
//! run is the lines of adjacent `//` comments that stand alone on their line, documentation
//! comments (`///`) left out. It is code when its text, without the markers, parses as a Swift
//! program and every statement of it does something: a declaration, a control statement, or a call
//! or an assignment, so a sentence that happens to parse is not code.
use super::trees::{descendants, token};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The lines a run has at least.
const RUN_LENGTH: usize = 3;
/// The words a comment starts with when it talks to a tool or marks a place.
const DIRECTIVES: [&str; 12] = [
    "swiftlint", "swiftformat", "swift-format", "sourcery", "periphery", "MARK", "TODO", "FIXME", "NOTE", "WARNING", "!", ":",
];

/// Parses a fragment of Swift: the tree, or none when the text has a syntax error.
pub type ParseFragment = fn(&str) -> Option<SyntaxNode>;

/// Reports the first line of a run of `//` comments that holds code.
pub struct CommentedOutCode {
    parse: ParseFragment,
    message: String,
}

impl CommentedOutCode {
    /// The check, reading fragments with `parse`.
    #[must_use]
    pub const fn new(parse: ParseFragment, message: String) -> Self {
        Self { parse, message }
    }
}

/// A `//` comment that stands alone on its line.
struct LineComment<'a> {
    span: Span,
    line: usize,
    body: &'a str,
}

/// The `//` comments of the tree with nothing before them on their line, in source order.
fn standalone<'a>(root: &'a SyntaxNode, lines: &[&str]) -> Vec<LineComment<'a>> {
    let mut found: Vec<LineComment<'a>> = descendants(root, "comment")
        .into_iter()
        .filter_map(|node| {
            let body = token(node)?.strip_prefix("//")?;
            let line = node.span.start_line();
            let before: String = lines.get(line - 1)?.chars().take(node.span.start_column() - 1).collect();
            (before.trim().is_empty() && !body.starts_with('/')).then_some(LineComment { span: node.span, line, body })
        })
        .collect();
    found.sort_by_key(|comment| comment.line);
    found
}

fn is_directive(body: &str) -> bool {
    let text = body.trim();
    DIRECTIVES.iter().any(|start| text.starts_with(start)) || body.starts_with(':') || body.starts_with('!')
}

/// The runs of adjacent lines, each as its comments.
fn runs<'a, 'b>(comments: &'b [LineComment<'a>]) -> Vec<&'b [LineComment<'a>]> {
    let breaks = |at: usize| at == 0 || comments[at].line != comments[at - 1].line + 1;
    let starts: Vec<usize> = (0..comments.len()).filter(|at| breaks(*at)).collect();
    let ends = starts.iter().skip(1).copied().chain(std::iter::once(comments.len()));
    starts.iter().copied().zip(ends).map(|(start, end)| &comments[start..end]).collect()
}

/// The `statement` nodes of a parsed program, in order.
fn statements_of<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for part in &node.children {
        match part.kind.as_str() {
            "statement" => found.push(part),
            "statements" | "statements_impl" => statements_of(part, found),
            _ => {}
        }
    }
}

/// Whether the statement is code whatever it holds, or an expression that calls or assigns.
fn does_something(statement: &SyntaxNode) -> bool {
    let first = statement.children.first().map(|part| part.kind.as_str());
    match first {
        Some("declaration" | "loop_statement" | "branch_statement" | "do_statement" | "defer_statement") => true,
        _ => !descendants(statement, "function_call_argument_clause").is_empty() || assigns(statement),
    }
}

fn assigns(statement: &SyntaxNode) -> bool {
    descendants(statement, "binary_operator").into_iter().any(|operator| {
        let text: String = super::trees::compact(operator);
        text.ends_with('=') && !matches!(text.as_str(), "==" | "!=" | "<=" | ">=" | "===" | "!==")
    })
}

impl CommentedOutCode {
    fn holds_code(&self, run: &[LineComment<'_>]) -> bool {
        if run.len() < RUN_LENGTH || run.iter().any(|comment| is_directive(comment.body)) {
            return false;
        }
        let text = run.iter().map(|comment| comment.body.trim_end()).collect::<Vec<_>>().join("\n");
        let Some(tree) = (self.parse)(&text) else { return false };
        let mut statements = Vec::new();
        statements_of(&tree, &mut statements);
        !statements.is_empty() && statements.iter().all(|statement| does_something(statement))
    }
}

impl RuleCheck for CommentedOutCode {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let lines: Vec<&str> = unit.text().lines().collect();
        let comments = standalone(root, &lines);
        runs(&comments)
            .into_iter()
            .filter(|run| self.holds_code(run))
            .map(|run| RuleMatch::at(run[0].span, self.message.clone()))
            .collect()
    }
}
