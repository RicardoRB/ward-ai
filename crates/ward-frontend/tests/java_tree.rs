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
    assert_eq!(names.len(), 13);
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

/// The kinds of the children of each `switchLabeledRule`, in order.
fn rules(node: &SyntaxNode, out: &mut Vec<Vec<String>>) {
    if node.kind == "switchLabeledRule" {
        out.push(node.children.iter().map(|child| child.kind.to_string()).collect());
    }
    for child in &node.children {
        rules(child, out);
    }
}

// 0.12.4's grammar: `CASE casePattern (',' casePattern)* guard? (ARROW | COLON) switchRuleOutcome`.
#[test]
fn a_case_label_with_several_patterns_gives_one_case_pattern_each() {
    let text = "class A {\n  int f(Object s) {\n    switch (s) {\n      case A _, B _,\n          C _ when ok() -> call();\n      default -> {}\n    }\n    return switch (s) {\n      case Circle _, Square _ -> 1;\n      case Line _ -> 2;\n      case Point(var _) -> 3;\n      default -> 4;\n    };\n  }\n}\n";
    let parsed = JavaFrontend.parse(&unit(text));
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics.first().map(|d| d.line()));
    let mut found = Vec::new();
    rules(&parsed.tree, &mut found);
    let kinds = |list: &[&str]| list.iter().map(|kind| (*kind).to_owned()).collect::<Vec<_>>();
    assert_eq!(found[0], kinds(&["'case'", "casePattern", "','", "casePattern", "','", "casePattern", "guard", "'->'", "switchRuleOutcome"]));
    assert_eq!(found[2], kinds(&["'case'", "casePattern", "','", "casePattern", "'->'", "switchRuleOutcome"]));
    assert_eq!(found[3], kinds(&["'case'", "casePattern", "'->'", "switchRuleOutcome"]));
}

#[test]
fn a_colon_label_with_several_patterns_parses() {
    let parsed = JavaFrontend.parse(&unit("class A {\n  void f(Object s) {\n    switch (s) {\n      case Circle _, Square _: call(); break;\n      default: break;\n    }\n  }\n}\n"));
    assert!(parsed.diagnostics.is_empty());
    let mut found = Vec::new();
    rules(&parsed.tree, &mut found);
    assert_eq!(found[0][..4], ["'case'", "casePattern", "','", "casePattern"].map(str::to_owned));
}

#[test]
fn a_comma_that_is_not_between_patterns_is_still_a_syntax_error() {
    let parsed = JavaFrontend.parse(&unit("class A {\n  int f(Object s) {\n    return switch (s) {\n      case Circle _, -> 1;\n      default -> 2;\n    };\n  }\n}\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
}

#[test]
fn a_lambda_of_var_parameters_has_a_var_parameter_list() {
    let source = "class A { void f() { java.util.function.BiFunction<Integer, Integer, Integer> g = (var a, final var b) -> a; } }\n";
    let parsed = JavaFrontend.parse(&unit(source));
    assert!(parsed.diagnostics.is_empty());
    let mut tree = String::new();
    dump(&parsed.tree, 0, &mut tree);
    assert!(tree.contains("lambdaLVTIList") && tree.contains("lambdaLVTIParameter"), "{tree}");
}

#[test]
fn a_receiver_parameter_and_a_varargs_with_annotations_have_their_own_nodes() {
    let source = "class A { void f(A this, String @Ann ... rest) {} int g(final int[] a[]) { return 0; } }\n";
    let parsed = JavaFrontend.parse(&unit(source));
    assert!(parsed.diagnostics.is_empty());
    let mut tree = String::new();
    dump(&parsed.tree, 0, &mut tree);
    assert!(tree.contains("receiverParameter") && tree.contains("variableDeclaratorId"), "{tree}");
}

/// The tokens of the first node of `kind` under `node`, joined by a space.
fn tokens_of(node: &SyntaxNode, kind: &str) -> Option<String> {
    if node.kind == kind {
        let mut leaves = Vec::new();
        collect(node, &mut leaves);
        return Some(leaves.join(" "));
    }
    node.children.iter().find_map(|child| tokens_of(child, kind))
}

#[test]
fn a_final_type_pattern_in_a_case_label_parses_and_keeps_its_modifier() {
    for (label, tokens) in [
        ("case final Integer n when n > 0 -> 1;", "final Integer n"),
        ("case final java.util.List<String> l -> 2;", "final java . util . List < String > l"),
        ("case Integer n -> 3;", "Integer n"),
    ] {
        let source = format!("class A {{ int f(Object o) {{ return switch (o) {{ {label} default -> 0; }}; }} }}\n");
        let parsed = JavaFrontend.parse(&unit(&source));
        assert!(parsed.diagnostics.is_empty(), "{label}");
        assert_eq!(tokens_of(&parsed.tree, "pattern").as_deref(), Some(tokens), "{label}");
    }
    let colon = "class A { void f(Object o) { switch (o) { case final String s: break; default: break; } } }\n";
    let parsed = JavaFrontend.parse(&unit(colon));
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(tokens_of(&parsed.tree, "switchLabel").as_deref(), Some("case final String s"));
}

#[test]
fn a_final_record_pattern_component_parses_and_keeps_its_modifier() {
    for (pattern, tokens) in [
        ("case Point(final int x, final int y) -> 1;", "final int x"),
        ("case Box(Point(int x, final var y)) -> 1;", "final var y"),
        ("case Pair<String>(final String a, String b) -> 1;", "final String a"),
        ("case Box(Point(final int x, var y)) -> 1; case Pair<String>(String a, final String b) -> 2;", "final String b"),
    ] {
        let source = format!("class A {{ int f(Object o) {{ return switch (o) {{ {pattern} default -> 0; }}; }} }}\n");
        let parsed = JavaFrontend.parse(&unit(&source));
        assert!(parsed.diagnostics.is_empty(), "{pattern}");
        let mut found = Vec::new();
        components(&parsed.tree, &mut found);
        assert!(found.iter().any(|t| t == tokens), "{pattern}: {found:?}");
    }
    let instanceof = "class A { boolean f(Object o) { return o instanceof Point(final int x, int y); } }\n";
    assert!(JavaFrontend.parse(&unit(instanceof)).diagnostics.is_empty());
    let method = "class A { void f(final int x, Object o) { try (final var r = open()) { } } }\n";
    assert!(JavaFrontend.parse(&unit(method)).diagnostics.is_empty());
    let broken = "class A { void f(Object o) { int x = (final; } }\n";
    assert!(!JavaFrontend.parse(&unit(broken)).diagnostics.is_empty());
}

fn components(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.kind == "componentPattern" {
        let mut leaves = Vec::new();
        collect(node, &mut leaves);
        out.push(leaves.join(" "));
    }
    node.children.iter().for_each(|child| components(child, out));
}
