//! `swift-commented-out-code`: three or more `//` lines in a row whose text is Swift statements.
//!
//! The comments are the comment tokens of the syntax tree, so the text of a string never counts. A
//! run is the lines of adjacent `//` comments that stand alone on their line, documentation
//! comments (`///`) left out. A tool or place mark (`TODO`, `MARK`, ..) splits a run, and a few
//! lines of prose before or after the code are set aside, unless they introduce it as an example. It
//! is code when the lines left, without the markers, parse as a Swift program and every statement of
//! it does something: a declaration, a control statement, or a call or an assignment, so a sentence
//! that happens to parse is not code.
use super::trees::{descendants, token};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The lines a run has at least.
const RUN_LENGTH: usize = 3;
/// The lines set aside at each end of a run when they are prose that does not read as a sentence.
/// shortcut: a longer tail of such lines hides the code, raise it if reports show that.
const PROSE_LINES: usize = 3;
/// The words that may stand before another word in Swift code.
const KEYWORDS: [&str; 52] = [
    "actor", "any", "associatedtype", "async", "await", "borrowing", "case", "catch", "class", "consuming", "convenience",
    "defer", "deinit", "distributed", "do", "dynamic", "else", "enum", "extension", "fileprivate", "final", "for", "func",
    "guard", "if", "import", "indirect", "infix", "init", "inout", "internal", "lazy", "let", "mutating", "nonisolated",
    "nonmutating", "open", "operator", "override", "postfix", "precedencegroup", "prefix", "private", "protocol", "public",
    "repeat", "required", "return", "some", "static", "struct", "subscript",
];
const MORE_KEYWORDS: [&str; 9] = ["switch", "throw", "try", "typealias", "unowned", "var", "weak", "where", "while"];
/// The words that may follow an expression: `x as T`, `x is T`, `x in`.
const INFIX_WORDS: [&str; 3] = ["as", "is", "in"];
/// The words of a comment that shows code instead of switching it off.
const EXAMPLE_WORDS: [&str; 3] = ["example", "usage", "e.g."];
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

/// Whether the line starts with two words no Swift code puts side by side, so it is prose.
fn is_sentence(body: &str) -> bool {
    let mut words = body.split_whitespace();
    let (Some(first), Some(second)) = (words.next(), words.next()) else { return false };
    let plain = |word: &str| word.trim_end_matches([',', '.']).chars().all(|c| c.is_alphabetic() || c == '\'');
    let keyword = KEYWORDS.iter().chain(&MORE_KEYWORDS).any(|word| *word == first);
    let follows = second.starts_with(|c: char| c.is_alphabetic()) && !INFIX_WORDS.iter().any(|word| second == *word || second.starts_with(&format!("{word}?")) || second.starts_with(&format!("{word}!")));
    plain(first) && !keyword && follows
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

/// Whether a line shows code: it names an example, or ends with `:` right before the code.
fn introduces_example(prose: &[LineComment<'_>]) -> bool {
    prose.iter().rev().find(|line| !line.body.trim().is_empty()).is_some_and(|line| line.body.trim_end().ends_with(':'))
        || prose.iter().any(|line| {
            let text = line.body.to_lowercase();
            EXAMPLE_WORDS.iter().any(|word| text.contains(word))
        })
}

impl CommentedOutCode {
    fn holds_code(&self, run: &[&LineComment<'_>]) -> bool {
        if run.len() < RUN_LENGTH {
            return false;
        }
        let text = run.iter().map(|comment| comment.body.trim_end()).collect::<Vec<_>>().join("\n");
        let Some(tree) = (self.parse)(&text) else { return false };
        let mut statements = Vec::new();
        statements_of(&tree, &mut statements);
        !statements.is_empty() && statements.iter().all(|statement| does_something(statement))
    }

    /// The first line of the largest block of code of `segment`, the prose in it set aside.
    fn code_in<'a, 'b>(&self, segment: &'b [LineComment<'a>]) -> Option<&'b LineComment<'a>> {
        let lines: Vec<(usize, &'b LineComment<'a>)> = segment.iter().enumerate().filter(|(_, line)| !is_sentence(line.body)).collect();
        for head in 0..=PROSE_LINES.min(lines.len()) {
            let rest: Vec<&LineComment<'_>> = lines[head..].iter().map(|(_, line)| *line).collect();
            let Some((at, first)) = lines.get(head) else { break };
            if introduces_example(&segment[..*at]) {
                break;
            }
            if (0..=PROSE_LINES.min(rest.len())).any(|tail| self.holds_code(&rest[..rest.len() - tail])) {
                return Some(first);
            }
        }
        None
    }
}

impl RuleCheck for CommentedOutCode {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let lines: Vec<&str> = unit.text().lines().collect();
        let comments = standalone(root, &lines);
        runs(&comments)
            .into_iter()
            .flat_map(|run| run.split(|comment| is_directive(comment.body)))
            .filter_map(|segment| self.code_in(segment))
            .map(|first| RuleMatch::at(first.span, self.message.clone()))
            .collect()
    }
}
