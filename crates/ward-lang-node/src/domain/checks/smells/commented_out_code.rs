//! The check of a run of `//` comments that holds code.
//!
//! The comments come from the comment tokens of the syntax tree, so the text of a string or a
//! template never counts. A run is the lines of adjacent line comments that stand alone on their
//! line. It is code when its text, without the `//` markers, parses as a program and holds a
//! statement that does something: a declaration, a control statement, or a call, an assignment, a
//! `return` or a `throw` that is certain to be code rather than a sentence.

use super::tree::children_of;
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
const DIRECTIVES: [&str; 12] = [
    "eslint", "@", "prettier-ignore", "istanbul", "c8", "#region", "#endregion", "/", "```", "tslint:", "v8 ignore",
    "biome-ignore",
];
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
    DIRECTIVES.iter().any(|start| text.starts_with(start)) || body.starts_with('/') || text.contains("```")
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

/// Whether the statement carries something no sentence has: a `;`, a literal, a member access or
/// another operator, as opposed to words and parentheses alone.
fn is_certain(statement: &SyntaxNode) -> bool {
    leaves(statement).iter().any(|leaf| {
        let kind = leaf.kind.as_str();
        kind.ends_with("Literal") || matches!(kind, "';'" | "'.'" | "'?.'" | "','" | "'=>'" | "'['" | "'{'" | "'new'" | "'await'")
    })
}

fn is_code(statements: &[&SyntaxNode]) -> bool {
    let simple = statements.iter().filter(|statement| SIMPLE.contains(&statement.kind.as_str())).count();
    statements.iter().any(|statement| DECLARATIONS.contains(&statement.kind.as_str()))
        || statements.iter().any(|statement| SIMPLE.contains(&statement.kind.as_str()) && is_certain(statement))
        || simple >= 2
}

fn jsx_path(unit: &SourceUnit) -> bool {
    unit.path().ends_with('x')
}

impl CommentedOutCodeCheck {
    fn holds_code(&self, run: &[LineComment<'_>], unit: &SourceUnit) -> bool {
        if run.iter().any(|comment| is_directive(comment.body)) {
            return false;
        }
        let text = run.iter().map(|comment| comment.body.trim_end()).collect::<Vec<_>>().join("\n");
        let Some(tree) = (self.parse)(&text, unit.language(), jsx_path(unit)) else { return false };
        let statements = program_statements(&tree);
        !statements.is_empty() && is_code(&statements)
    }
}

impl RuleCheck for CommentedOutCodeCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let lines: Vec<&str> = unit.text().lines().collect();
        let comments = standalone(root, &lines);
        runs(&comments)
            .into_iter()
            .filter(|run| self.holds_code(run, unit))
            .map(|run| RuleMatch::at(run[0].node.span, self.message.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::checks::smells::tree::fixtures::parsed;
    use ward_frontend::{JavaScriptFrontend, TypeScriptFrontend};

    fn parse(text: &str, language: AnalysisLanguage, jsx: bool) -> Option<SyntaxNode> {
        match language {
            AnalysisLanguage::JavaScript => JavaScriptFrontend::shape_text(text).ok(),
            _ => TypeScriptFrontend::shape_text(text, jsx).ok(),
        }
    }

    fn found(path: &str, text: &str) -> Vec<(usize, usize)> {
        let (unit, tree) = parsed(path, text);
        CommentedOutCodeCheck::new(parse, "m".to_owned()).matches(&tree, &unit).iter().filter_map(|found| found.span).map(|span| (span.start_line(), span.start_column())).collect()
    }

    #[test]
    fn a_run_of_code_is_reported_once_at_its_first_line() {
        assert_eq!(found("a.ts", "x();\n  // const a = f(1);\n  // g(a);\ny();"), vec![(2, 3)]);
    }

    #[test]
    fn two_runs_apart_are_two_findings() {
        assert_eq!(found("a.ts", "// a = f(1);\nx();\n// b = g(2);"), vec![(1, 1), (3, 1)]);
    }

    #[test]
    fn words_labels_and_urls_are_not_code() {
        for comment in ["// deprecated", "// Note: see below", "// TODO: x", "// https://example.com", "// Note (important)", "// key = value", "// return early"] {
            assert!(found("a.ts", comment).is_empty(), "{comment}");
        }
    }

    #[test]
    fn a_call_without_a_semicolon_is_code_when_it_reads_a_member_or_a_literal() {
        assert_eq!(found("a.ts", "// console.log(a)").len(), 1);
        assert_eq!(found("a.ts", "// run(1)").len(), 1);
    }

    #[test]
    fn directives_and_tagged_lines_hide_the_run() {
        for run in ["// eslint-disable-next-line\n// a = f(1);", "// @example\n// a = f(1);", "// ```\n// a = f(1);\n// ```", "/// <reference types=\"node\" />", "// #region x\n// a = f(1);"] {
            assert!(found("a.ts", run).is_empty(), "{run}");
        }
    }

    #[test]
    fn block_comments_and_trailing_comments_are_skipped() {
        assert!(found("a.ts", "/* a = f(1); */\n/**\n * b = g(2);\n */\nx = 1; // c = h(3);").is_empty());
    }

    #[test]
    fn text_inside_a_string_or_template_is_not_a_comment() {
        assert!(found("a.ts", "const a = \"// b = f(1);\";\nconst c = `// d = g(2);`;").is_empty());
    }

    #[test]
    fn a_blank_line_ends_a_run_so_each_part_is_judged_alone() {
        assert_eq!(found("a.ts", "// a = f(1);\n\n// Note: b\n// c = g(2);"), vec![(1, 1), (3, 1)]);
        assert!(found("a.ts", "// a = f(1);\n// Note: b\n// c d").is_empty());
    }

    #[test]
    fn javascript_runs_are_parsed_as_javascript() {
        assert_eq!(found("a.js", "// if (a) {\n//   run(a);\n// }"), vec![(1, 1)]);
    }

    #[test]
    fn a_fragment_that_does_not_parse_is_not_code() {
        assert!(found("a.ts", "// }\n// a = ;").is_empty());
    }
}
