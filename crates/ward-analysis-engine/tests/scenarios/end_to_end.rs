//! The engine over the golden trees of the spike: a fake `LanguageFrontend` returns the tree that
//! the ANTLR frontend produced for a syntax fixture, with the token texts read from the fixture.
use super::common::{FixedFrontend, engine, forbidden, support, unit};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, Span, SyntaxNode};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The code point offset of each line start of `text`.
fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (offset, c) in text.chars().enumerate() {
        if c == '\n' {
            starts.push(offset + 1);
        }
    }
    starts
}

/// `kind L:C-L:C`, the end column inclusive.
fn parse_line(line: &str, chars: &[char], starts: &[usize]) -> (usize, SyntaxNode) {
    let indent = line.len() - line.trim_start().len();
    let (kind, range) = line.trim_start().rsplit_once(' ').expect("a span");
    let (from, to) = range.split_once('-').expect("a range");
    let point = |text: &str| -> (usize, usize) {
        let (l, c) = text.split_once(':').expect("line:column");
        (l.parse().expect("line"), c.parse().expect("column"))
    };
    let ((sl, sc), (el, ec)) = (point(from), point(to));
    let (start, end) = (
        starts[sl - 1] + sc - 1,
        (starts[el - 1] + ec).min(chars.len()),
    );
    let span = Span::new(sl, sc, el, ec, start, end.max(start)).expect("span");
    let mut node = SyntaxNode::leaf(kind, span);
    node.fields.insert(
        "text".to_owned(),
        chars[start..end.max(start)].iter().collect(),
    );
    (indent / 2, node)
}

/// Builds the tree; a node that gets children is a rule node and loses its `text`.
fn load(golden: &str, source: &str) -> SyntaxNode {
    let chars: Vec<char> = source.chars().collect();
    let starts = line_starts(source);
    let mut stack: Vec<(usize, SyntaxNode)> = Vec::new();
    for line in golden.lines() {
        let (depth, node) = parse_line(line, &chars, &starts);
        while stack.last().is_some_and(|(d, _)| *d >= depth) {
            fold(&mut stack);
        }
        stack.push((depth, node));
    }
    while stack.len() > 1 {
        fold(&mut stack);
    }
    let mut root = stack.pop().expect("a root").1;
    strip_text(&mut root);
    root
}

fn fold(stack: &mut Vec<(usize, SyntaxNode)>) {
    let (_, child) = stack.pop().expect("a node");
    stack.last_mut().expect("a parent").1.children.push(child);
}

fn strip_text(node: &mut SyntaxNode) {
    if !node.children.is_empty() {
        node.fields.remove("text");
    }
    node.children.iter_mut().for_each(strip_text);
}

fn golden_unit(
    language: AnalysisLanguage,
    folder: &str,
    name: &str,
    path: &str,
) -> (SourceUnit, SyntaxNode) {
    let source = fs::read_to_string(
        root()
            .join("ward-frontend-antlr/src/test/resources/syntax")
            .join(folder)
            .join(name),
    )
    .expect("fixture");
    let golden = fs::read_to_string(
        root()
            .join("spike/golden")
            .join(folder)
            .join(format!("{name}.tree")),
    )
    .expect("golden");
    (unit(path, language, &source), load(&golden, &source))
}

use ward_analysis_api::domain::ir::SourceUnit;

fn places(
    result: &ward_analysis_engine::domain::rule::RuleRunResult,
) -> Vec<(String, usize, usize)> {
    result
        .findings()
        .iter()
        .map(|f| {
            (
                f.file().unwrap_or("").to_owned(),
                f.line().unwrap_or(0),
                f.column().unwrap_or(0),
            )
        })
        .collect()
}

#[test]
fn a_forbidden_node_rule_reports_the_places_of_the_golden_python_tree() {
    let (python, tree) = golden_unit(
        AnalysisLanguage::Python,
        "python",
        "generic-class.py",
        "app/box.py",
    );
    let frontend = Arc::new(FixedFrontend::default().with("app/box.py", tree, vec![]));
    let rules = [
        forbidden(
            "ward:python/functions",
            AnalysisLanguage::Python,
            &["funcdef"],
            "",
        ),
        forbidden(
            "ward:python/box",
            AnalysisLanguage::Python,
            &["classdef"],
            "text = \"^classBox\"\n",
        ),
        forbidden(
            "ward:python/other",
            AnalysisLanguage::Python,
            &["classdef"],
            "text = \"^classCrate\"\n",
        ),
    ];
    let result = engine().run(
        &[python],
        &[support(AnalysisLanguage::Python, &frontend)],
        &rules,
    );
    assert_eq!(
        places(&result),
        [
            ("app/box.py".to_owned(), 1, 1),
            ("app/box.py".to_owned(), 2, 5)
        ]
    );
    assert_eq!(result.findings()[1].rule_id(), "ward:python/functions");
    assert!(
        result.findings()[1]
            .message()
            .starts_with("found def__init__(")
    );
}

#[test]
fn the_same_run_handles_two_languages_and_sorts_by_file() {
    let (python, python_tree) = golden_unit(
        AnalysisLanguage::Python,
        "python",
        "generic-class.py",
        "z.py",
    );
    let (java, java_tree) = golden_unit(
        AnalysisLanguage::Java,
        "java",
        "method-references.java",
        "src/main/A.java",
    );
    let python_frontend = Arc::new(FixedFrontend::default().with("z.py", python_tree, vec![]));
    let java_frontend =
        Arc::new(FixedFrontend::default().with("src/main/A.java", java_tree, vec![]));
    let rules = [
        forbidden(
            "ward:python/functions",
            AnalysisLanguage::Python,
            &["funcdef"],
            "",
        ),
        forbidden(
            "ward:java/methods",
            AnalysisLanguage::Java,
            &["methodDeclaration"],
            "",
        ),
        forbidden(
            "ward:java/test-only",
            AnalysisLanguage::Java,
            &["methodDeclaration"],
            "sources = \"test\"\n",
        ),
    ];
    let result = engine().run(
        &[python, java],
        &[
            support(AnalysisLanguage::Python, &python_frontend),
            support(AnalysisLanguage::Java, &java_frontend),
        ],
        &rules,
    );
    assert_eq!(
        places(&result),
        [
            ("src/main/A.java".to_owned(), 15, 3),
            ("src/main/A.java".to_owned(), 36, 10),
            ("z.py".to_owned(), 2, 5),
        ]
    );
}
