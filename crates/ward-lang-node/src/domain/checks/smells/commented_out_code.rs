//! The check of a run of `//` comments that holds code.
//!
//! The comments come from the comment tokens of the syntax tree, so the text of a string or a
//! template never counts. A run is the lines of adjacent line comments that stand alone on their
//! line. A place mark (`TODO`, `FIXME`, ..) splits a run, and a few lines of prose before
//! or after the code are set aside, unless they introduce it as an example. It is code when the
//! lines left, without the `//` markers, parse as a program and hold a statement that does something: a declaration, a control statement, or a call, an assignment, a
//! `return` or a `throw` that is certain to be code rather than a sentence.

use super::tree::{child, children_of};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, RuleCheck, leaf_text, leaves, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The statements that are code whatever they hold.
const DECLARATIONS: [&str; 11] = [
    "variableStatement",
    "functionDeclaration",
    "classDeclaration",
    "importStatement",
    "exportStatement",
    "ifStatement",
    "iterationStatement",
    "switchStatement",
    "tryStatement",
    "interfaceDeclaration",
    "typeAliasDeclaration",
];
/// The statements that are code only when something else shows it is not a sentence.
const SIMPLE: [&str; 3] = ["expressionStatement", "returnStatement", "throwStatement"];
/// The words a comment starts with when it talks to a tool.
const DIRECTIVES: [&str; 11] = [
    "eslint", "@", "prettier-ignore", "istanbul", "c8", "#region", "#endregion", "/", "tslint:", "v8 ignore",
    "biome-ignore",
];
/// The words a comment starts with when it marks a place to come back to.
const MARKS: [&str; 5] = ["TODO", "FIXME", "XXX", "HACK", "NOTE"];
/// The lines of prose set aside at each end of a run.
/// shortcut: longer prose hides the code, raise it if reports show that.
const PROSE_LINES: usize = 3;
/// The words of a comment that shows code instead of switching it off.
const EXAMPLE_WORDS: [&str; 3] = ["example", "usage", "e.g."];
/// Parses a fragment as the language of the unit: the tree, or none when the text has a syntax error.
pub type ParseFragment = fn(&str, AnalysisLanguage, bool) -> Option<SyntaxNode>;

/// Reports the first line of a run of `//` comments that holds code.
#[derive(Debug, Clone)]
pub struct CommentedOutCodeCheck {
    parse: ParseFragment,
    message: String,
}

impl CommentedOutCodeCheck {
    /// The check, reading code fragments with `parse`.
    #[must_use]
    pub const fn new(parse: ParseFragment, message: String) -> Self {
        Self { parse, message }
    }
}

/// A `//` comment that stands alone on its line.
struct LineComment<'a> {
    node: &'a SyntaxNode,
    line: usize,
    body: &'a str,
}

/// The `//` comments of the tree that have nothing before them on their line, in source order.
fn standalone<'a>(root: &'a SyntaxNode, lines: &[&str]) -> Vec<LineComment<'a>> {
    let mut found: Vec<LineComment<'a>> = visits(root, &|kind| kind == COMMENT_KIND)
        .into_iter()
        .filter_map(|visit| {
            let node = visit.node;
            let body = leaf_text(node).strip_prefix("//")?;
            let line = node.span.start_line();
            let before: String = lines.get(line - 1)?.chars().take(node.span.start_column() - 1).collect();
            (before.trim().is_empty() && node.span.end_line() == line).then_some(LineComment { node, line, body })
        })
        .collect();
    found.sort_by_key(|comment| comment.line);
    found
}

fn is_directive(body: &str) -> bool {
    let text = body.trim();
    DIRECTIVES.iter().any(|start| text.starts_with(start)) || body.starts_with('/')
}

fn is_mark(body: &str) -> bool {
    MARKS.iter().any(|mark| body.trim().starts_with(mark))
}

/// Whether a run is left alone whole: it talks to a tool or shows a fenced block.
fn is_set_aside(run: &[LineComment<'_>]) -> bool {
    run.iter().any(|comment| is_directive(comment.body) || comment.body.contains("```"))
}

/// Whether the prose before code introduces it: it names an example, or ends with `:`.
fn introduces_example(prose: &[LineComment<'_>]) -> bool {
    prose.last().is_some_and(|line| line.body.trim_end().ends_with(':'))
        || prose.iter().any(|line| {
            let text = line.body.to_lowercase();
            EXAMPLE_WORDS.iter().any(|word| text.contains(word))
        })
}

/// The runs of adjacent lines, each as its comments.
fn runs<'a, 'b>(comments: &'b [LineComment<'a>]) -> Vec<&'b [LineComment<'a>]> {
    let mut runs = Vec::new();
    let mut start = 0;
    for at in 1..=comments.len() {
        if at == comments.len() || comments[at].line != comments[at - 1].line + 1 {
            runs.push(&comments[start..at]);
            start = at;
        }
    }
    runs
}

/// The statements of a parsed program.
fn program_statements(tree: &SyntaxNode) -> Vec<&SyntaxNode> {
    children_of(tree, "sourceElements")
        .flat_map(|list| children_of(list, "sourceElement"))
        .flat_map(|element| {
            let own = children_of(element, "statement");
            own.filter_map(|statement| statement.children.first())
        })
        .collect()
}

/// Whether the tree below `node` holds an assignment, an arrow, `new` or `await`.
fn has_operation(node: &SyntaxNode) -> bool {
    let assigns = node.kind == "singleExpression" && node.children.iter().any(|part| matches!(part.kind.as_str(), "'='" | "assignmentOperator"));
    assigns || matches!(node.kind.as_str(), "'=>'" | "'new'" | "'await'") || node.children.iter().any(has_operation)
}

/// Whether the statement ends with its own `;`.
fn has_semicolon(statement: &SyntaxNode) -> bool {
    child(statement, "';'").is_some() || child(statement, "eos").is_some_and(|eos| child(eos, "';'").is_some())
}

/// The `arguments` nodes below `node`.
fn calls<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == "arguments" {
        found.push(node);
    }
    node.children.iter().for_each(|part| calls(part, found));
}

/// Whether the `(` of a call follows the callee with nothing between them. Prose such as
/// `Retry later (once)` parses as a call too, but code is written `retry(once)`.
fn is_attached(arguments: &SyntaxNode, chars: &[char]) -> bool {
    let start = arguments.span.start_offset();
    start > 0 && chars.get(start - 1).is_some_and(|before| !before.is_whitespace())
}

/// Whether the statement has a call written with its `(` attached to the callee, an assignment, an
/// arrow, `new` or `await`, or its own `;`: something a sentence does not have. A literal, a comma, a
/// dot, an operator or a name followed by a space and a parenthesis is not enough.
fn is_certain(statement: &SyntaxNode, chars: &[char]) -> bool {
    let mut found = Vec::new();
    calls(statement, &mut found);
    found.iter().any(|arguments| is_attached(arguments, chars)) || has_operation(statement) || has_semicolon(statement)
}

/// Whether the run is one line that is a chain of calls with no `;` whose arguments are all bare names, a
/// usage note such as `app.get(path, handler)`.
fn is_usage_note(run_len: usize, statements: &[&SyntaxNode]) -> bool {
    let [statement] = statements else { return false };
    let mut found = Vec::new();
    calls(statement, &mut found);
    let bare = |arguments: &&SyntaxNode| {
        let list = child(arguments, "argumentList").unwrap_or(arguments);
        children_of(list, "argument").all(is_bare_argument)
    };
    run_len == 1 && !found.is_empty() && found.iter().all(bare) && !has_semicolon(statement) && !has_operation(statement)
}

/// Whether an argument is names alone: identifiers, joined by operators or spread.
fn is_bare_argument(argument: &SyntaxNode) -> bool {
    const JOINERS: [&str; 11] = ["'-'", "'+'", "'*'", "'/'", "'%'", "'&&'", "'||'", "'.'", "'...'", "'&'", "'|'"];
    let tokens = leaves(argument);
    tokens.iter().any(|leaf| leaf.kind == "Identifier") && tokens.iter().all(|leaf| leaf.kind == "Identifier" || JOINERS.contains(&leaf.kind.as_str()))
}

/// Whether an expression statement is only a name, a literal, a parenthesised literal or a comma
/// list of them, with signs: a word or a number in a comment, whatever its `;`.
fn is_trivial(statement: &SyntaxNode) -> bool {
    const PARTS: [&str; 6] = ["Identifier", "','", "'('", "')'", "'-'", "'+'"];
    let mut found = Vec::new();
    calls(statement, &mut found);
    statement.kind == "expressionStatement"
        && found.is_empty()
        && leaves(statement).iter().all(|leaf| {
            let kind = leaf.kind.as_str();
            PARTS.contains(&kind) || kind.ends_with("Literal") || matches!(kind, "';'" | "'null'" | "'undefined'")
        })
}

fn is_code(statements: &[&SyntaxNode], chars: &[char]) -> bool {
    statements.iter().any(|statement| DECLARATIONS.contains(&statement.kind.as_str()))
        || statements.iter().any(|statement| SIMPLE.contains(&statement.kind.as_str()) && !is_trivial(statement) && is_certain(statement, chars))
}

/// Marks the code points that the leaves of the tree cover.
fn mark_covered(node: &SyntaxNode, covered: &mut [bool]) {
    if node.children.is_empty() {
        let (start, end) = (node.span.start_offset(), node.span.end_offset());
        covered.iter_mut().take(end).skip(start).for_each(|mark| *mark = true);
    }
    node.children.iter().for_each(|part| mark_covered(part, covered));
}

/// Whether every character of `text` that is not a blank lies inside a leaf of the tree. A
/// frontend that repairs a fragment by dropping text (a type annotation it cannot read, a mask)
/// returns a tree with gaps, and the text it dropped is not code that parses.
fn covers_text(tree: &SyntaxNode, text: &str) -> bool {
    let mut covered = vec![false; text.chars().count()];
    mark_covered(tree, &mut covered);
    text.chars().zip(covered).all(|(character, marked)| marked || character.is_whitespace())
}

fn jsx_path(unit: &SourceUnit) -> bool {
    unit.path().ends_with('x')
}

impl CommentedOutCodeCheck {
    fn holds_code(&self, run: &[LineComment<'_>], unit: &SourceUnit) -> bool {
        let text = run.iter().map(|comment| comment.body.trim_end()).collect::<Vec<_>>().join("\n");
        let Some(tree) = (self.parse)(&text, unit.language(), jsx_path(unit)) else { return false };
        if !covers_text(&tree, &text) {
            return false;
        }
        let statements = program_statements(&tree);
        let chars: Vec<char> = text.chars().collect();
        !statements.is_empty() && is_code(&statements, &chars) && !is_usage_note(run.len(), &statements)
    }

    /// The first line of the largest block of code of `segment`, the prose at its ends set aside.
    fn code_in<'a, 'b>(&self, segment: &'b [LineComment<'a>], unit: &SourceUnit) -> Option<&'b LineComment<'a>> {
        let heads = 0..=PROSE_LINES.min(segment.len());
        // a line that ends as code does, such as `export interface A {`, is no prose
        let prose = |head: usize| !segment[..head].iter().any(|line| line.body.trim_end().ends_with([';', '{', '}', '(', ',']));
        let shown = |head: usize| prose(head) && introduces_example(&segment[..head]) && !self.holds_code(&segment[..head], unit);
        if heads.clone().skip(1).any(shown) {
            return None;
        }
        heads.into_iter().find_map(|head| {
            let rest = &segment[head..];
            let mut blocks = (0..=PROSE_LINES.min(rest.len())).map(|tail| &rest[..rest.len() - tail]);
            let code = blocks.any(|block| !block.is_empty() && self.holds_code(block, unit));
            rest.first().filter(|_| code)
        })
    }
}

impl RuleCheck for CommentedOutCodeCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let lines: Vec<&str> = unit.text().lines().collect();
        let comments = standalone(root, &lines);
        runs(&comments)
            .into_iter()
            .filter(|run| !is_set_aside(run))
            .flat_map(|run| run.split(|comment| is_mark(comment.body)))
            .filter_map(|segment| self.code_in(segment, unit))
            .map(|first| RuleMatch::at(first.node.span, self.message.clone()))
            .collect()
    }
}
