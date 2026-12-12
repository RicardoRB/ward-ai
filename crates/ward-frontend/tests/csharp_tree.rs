//! The C# syntax fixtures give the tree of the Java `SpikeTreeDumpTest`, and a broken file gives
//! one syntax finding.

mod common;

use common::dump;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::csharp::CSharpFrontend;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

// The fixtures sit under src/test/resources, which the `ward` gate skips.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/test/resources/csharp")
}

fn unit(text: &str) -> SourceUnit {
    SourceUnit::new("m.cs", AnalysisLanguage::CSharp, text).unwrap()
}

fn tree(text: &str) -> String {
    let parsed = CSharpFrontend.parse(&unit(text));
    assert!(parsed.diagnostics.is_empty(), "{text}");
    let mut actual = String::new();
    dump(&parsed.tree, 0, &mut actual);
    actual
}

#[test]
fn every_syntax_fixture_gives_the_java_tree() {
    let mut names: Vec<_> = fs::read_dir(fixtures())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 15);
    for name in names {
        let text = fs::read_to_string(fixtures().join(&name)).unwrap();
        let golden =
            fs::read_to_string(root().join("golden/csharp").join(format!("{name}.tree"))).unwrap();
        assert_eq!(tree(&text), golden, "{name}");
    }
}

#[test]
fn a_token_carries_its_text() {
    let parsed = CSharpFrontend.parse(&unit("class A { int x = 1; }\n"));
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
    let parsed = CSharpFrontend.parse(&unit("class A { int x = ; }\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
    let finding = &parsed.diagnostics[0];
    assert_eq!(finding.rule_id(), "syntax");
    assert_eq!(finding.file(), Some("m.cs"));
    assert!(finding.line().is_some());
    assert!(parsed.tree.children.is_empty());
}

#[test]
fn the_grammar_readings_tree_sitter_does_not_share_are_rebuilt() {
    // Each line is a shape where tree-sitter and the grammar group differently; the kinds named
    // are the grammar's.
    let cases = [
        ("class A { bool M() => x is null || y; }", "'||'"),
        ("class A { object M() => (B)(o); }", "parenthesized_expression"),
        ("class A { void M() { await F(); } }", "local_function_declaration"),
        ("class A { void M() { await t; } }", "local_variable_declaration"),
        ("class A { void M() { var (a, b) = p; } }", "assignment_operator"),
        ("class A { object M() => new L { 1 }; }", "array_creation_expression"),
        ("class A { int M() { return w * h; } }", "pointer_type"),
        ("class A { void M<T>() where T : allows ref struct { } }", "'allows'"),
        ("enum E { A };", "';'"),
    ];
    for (text, kind) in cases {
        let actual = tree(text);
        assert!(actual.contains(&format!("{kind} ")), "{text}\n{actual}");
    }
}

#[test]
fn a_conditional_access_belongs_to_the_last_operand() {
    let actual = tree("class A { bool M() => x || s?.M == Y; }");
    let depth = |token: &str| {
        let line = actual.lines().find(|l| l.trim_start().starts_with(token)).unwrap();
        line.len() - line.trim_start().len()
    };
    assert!(depth("'||'") < depth("'=='"), "{actual}");
}

#[test]
fn a_nul_byte_does_not_stop_the_parse() {
    let parsed = CSharpFrontend.parse(&unit("class A { string s = \"\0\"; }\n"));
    assert!(parsed.diagnostics.is_empty());
}

#[test]
fn a_collection_initializer_of_braced_elements_has_an_element_initializer_each() {
    let dumped = tree("class A { void F() { var d = new Dictionary<int, int>() { { 1, 2 }, { 3, 4 } }; var l = new List<int>() { 1, 2 }; } }\n");
    assert!(dumped.contains("element_initializer") && dumped.contains("expression_list"), "{dumped}");
}
