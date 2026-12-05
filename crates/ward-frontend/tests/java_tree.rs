//! The Java syntax fixtures give the tree of the Java `SpikeTreeDumpTest`, and a broken file
//! gives one syntax finding.

mod common;

use common::dump;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

// Java fixtures sit under src/test/resources, which the Java `ward` gate skips.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/test/resources/java")
}

fn unit(text: &str) -> SourceUnit {
    SourceUnit::new("m.java", AnalysisLanguage::Java, text).unwrap()
}

#[test]
fn every_syntax_fixture_gives_the_java_tree() {
    let mut names: Vec<_> = fs::read_dir(fixtures())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 11);
    for name in names {
        let text = fs::read_to_string(fixtures().join(&name)).unwrap();
        let parsed = JavaFrontend.parse(&unit(&text));
        assert!(parsed.diagnostics.is_empty(), "{name}");
        let mut actual = String::new();
        dump(&parsed.tree, 0, &mut actual);
        let golden =
            fs::read_to_string(root().join("golden/java").join(format!("{name}.tree"))).unwrap();
        assert_eq!(actual, golden, "{name}");
    }
}

#[test]
fn a_token_carries_its_text() {
    let parsed = JavaFrontend.parse(&unit("class A { int x = 1; }\n"));
    let mut leaves = Vec::new();
    collect(&parsed.tree, &mut leaves);
    assert_eq!(
        leaves,
        ["class", "A", "{", "int", "x", "=", "1", ";", "}", "<EOF>"]
    );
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
    let parsed = JavaFrontend.parse(&unit("class A { int x = ; }\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
    let finding = &parsed.diagnostics[0];
    assert_eq!(finding.rule_id(), "syntax");
    assert_eq!(finding.file(), Some("m.java"));
    assert!(finding.line().is_some());
    assert!(parsed.tree.children.is_empty());
}

#[test]
fn a_nul_byte_does_not_stop_the_parse() {
    let parsed = JavaFrontend.parse(&unit("class A { String s = \"\0\"; }\n"));
    assert!(parsed.diagnostics.is_empty());
}
