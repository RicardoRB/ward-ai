//! The C# syntax fixtures give the tree of the Java `SpikeTreeDumpTest`, and a broken file gives
//! one syntax finding.

#[path = "../../ward-frontend-core/tests/support/dump.rs"]
mod common;
#[path = "../../ward-frontend-core/tests/support/leaves.rs"]
mod leaves;

use common::dump;
use leaves::collect;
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
    assert_eq!(names.len(), 16);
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
fn a_union_of_plain_names_is_a_union_and_not_a_method() {
    let cases = [
        "public union Pet(Cat, Dog);",
        "union Pet(Cat, Dog);",
        "class N { public union Inner(Cat, Dog); }",
        "class N { union Inner(Cat, Dog); }",
    ];
    for text in cases {
        let actual = tree(text);
        assert!(actual.contains("union_declaration "), "{text}\n{actual}");
        assert!(!actual.contains("method_declaration "), "{text}\n{actual}");
    }
}

#[test]
fn the_parenthesis_that_closes_the_cases_is_found_past_comments_and_directives() {
    let actual = tree("union Pet(Cat, Dog // )\n#if NEVER\n, Fish)\n#endif\n);");
    assert!(actual.contains("')' 5:1-5:1"), "{actual}");
}

#[test]
fn union_stays_a_name_where_no_union_is_declared() {
    let cases = [
        "class union { }",
        "class C { union M() => null; union F; union P { get; set; } }",
        "class C { union M(int a); union G<T>(T x) => x; union A(__arglist); }",
        "class C { void M(union union) { union x = union(union, 2); x = new union(x); } }",
        "class C { void M() { union F(int x) => x; var z = union is (1, 2); } }",
        "enum E { union, other }",
    ];
    for text in cases {
        let actual = tree(text);
        assert!(!actual.contains("union_declaration "), "{text}\n{actual}");
    }
}

#[test]
fn the_rewrites_leave_comments_and_strings_as_written() {
    let text = "class C { void M(object v) {\n// union set\n(a, b) = (b, a);\n\
        var s = \"(int, int)[] union A(B);\"; var t = v is (int, int)[] p; } }";
    let actual = tree(text);
    assert_eq!(actual.matches("tuple_type ").count(), 1, "{actual}");
    assert!(actual.contains("assignment_operator "), "{actual}");
    assert!(!actual.contains("union_declaration "), "{actual}");
}

#[test]
fn a_tuple_type_before_brackets_is_a_tuple_type_wherever_it_stands() {
    let cases = [
        "v is (int, int)[]",
        "v is not (string?, string?)[] p",
        "v is (int, int)?[] p",
        "v is (int, int)[,][] p",
        "v is null or (int, int)[]",
        "v is [(int, int)[] x, ..]",
        "v is { P: (int, int)[] x }",
        "v as (int, int)[]",
        "typeof((int, int)[])",
        "((int,\n// second (\nint)[])v",
        "v is (int A, /* ) */ List<int> B)\n[] p",
    ];
    for case in cases {
        let actual = tree(&format!("class C {{ object M(object v) => {case}; }}"));
        assert!(actual.contains("tuple_type "), "{case}\n{actual}");
    }
}

#[test]
fn a_malformed_union_or_tuple_array_is_a_syntax_error_where_it_breaks() {
    let cases = [
        ("public union Pet(int,);", 21),
        ("public union Pet(,int);", 18),
        ("public union Pet(int, string)", 21),
        ("public union Pet(int, string) x;", 21),
        ("public union Pet(int, string) {", 31),
        ("class C { bool M(object v) => v is (int, )[] p; }", 42),
        ("class C { bool M(object v) => v is (int, int)[ p; }", 49),
    ];
    for (text, column) in cases {
        let error = CSharpFrontend::shape_text(text).err();
        assert_eq!(error, Some((1, column)), "{text}");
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

fn leaves_of_kind<'a>(node: &'a SyntaxNode, kind: &str, out: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        out.push(node);
    }
    for child in &node.children {
        leaves_of_kind(child, kind, out);
    }
}

#[test]
fn a_skipped_section_keeps_its_text_in_the_skipped_field_and_a_comment_in_the_text_field() {
    let parsed = CSharpFrontend.parse(&unit("#if false\nint x;\n#endif\n// note\nclass A { }\n"));
    assert!(parsed.diagnostics.is_empty());
    let mut skipped = Vec::new();
    leaves_of_kind(&parsed.tree, "skipped", &mut skipped);
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].fields.get("skipped").map(String::as_str), Some("int x;\n"));
    assert!(!skipped[0].fields.contains_key("text"));
    let mut comments = Vec::new();
    leaves_of_kind(&parsed.tree, "comment", &mut comments);
    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0].fields.get("text").map(String::as_str), Some("// note"));
    assert!(!comments[0].fields.contains_key("skipped"));
}
