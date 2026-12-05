//! The Python syntax fixtures give the tree of the Java `SpikeTreeDumpTest`, and a broken file
//! gives one syntax finding.

mod common;

use common::dump;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::python::PythonFrontend;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn unit(text: &str) -> SourceUnit {
    SourceUnit::new("m.py", AnalysisLanguage::Python, text).unwrap()
}

#[test]
fn every_syntax_fixture_gives_the_java_tree() {
    let mut names: Vec<_> = fs::read_dir(root().join("fixtures/python"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 18);
    for name in names {
        let text = fs::read_to_string(root().join("fixtures/python").join(&name)).unwrap();
        let parsed = PythonFrontend.parse(&unit(&text));
        assert!(parsed.diagnostics.is_empty(), "{name}");
        let mut actual = String::new();
        dump(&parsed.tree, 0, &mut actual);
        let golden =
            fs::read_to_string(root().join("golden/python").join(format!("{name}.tree"))).unwrap();
        assert_eq!(actual, golden, "{name}");
    }
}

#[test]
fn a_token_carries_its_text() {
    let parsed = PythonFrontend.parse(&unit("x = 1\n"));
    let mut leaves = Vec::new();
    collect(&parsed.tree, &mut leaves);
    assert_eq!(leaves, ["x", "=", "1", "\n", "<EOF>"]);
}

fn collect(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.children.is_empty() {
        out.push(node.fields["text"].clone());
    }
    for child in &node.children {
        collect(child, out);
    }
}

#[test]
fn a_file_with_a_syntax_error_gives_one_finding_and_no_tree() {
    let parsed = PythonFrontend.parse(&unit("def f(x:\n    pass\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
    let finding = &parsed.diagnostics[0];
    assert_eq!(finding.rule_id(), "syntax");
    assert_eq!(finding.file(), Some("m.py"));
    assert!(finding.line().is_some());
    assert!(parsed.tree.children.is_empty());
}

#[test]
fn a_nul_byte_does_not_stop_the_parse() {
    let parsed = PythonFrontend.parse(&unit("x = '\0'\ny = 2\n"));
    assert!(parsed.diagnostics.is_empty());
}
