//! The empty interpolated string `$""`, which tree-sitter-c-sharp 0.24 rejects, is read as an
//! interpolated string with no text and no hole, at the places of the source.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_frontend::infrastructure::csharp::CSharpFrontend;

fn shape(text: &str) -> SyntaxNode {
    CSharpFrontend::shape_text(text).unwrap_or_else(|at| panic!("{at:?}: {text}"))
}

/// Every interpolated string of `node`, each as its kind and the text and columns of its tokens.
fn interpolated(node: &SyntaxNode, found: &mut Vec<String>) {
    if node.kind == "interpolated_regular_string_expression" {
        let mut tokens = String::new();
        written(node, &mut tokens);
        found.push(tokens);
    }
    node.children.iter().for_each(|child| interpolated(child, found));
}

fn written(node: &SyntaxNode, out: &mut String) {
    if let Some(text) = node.fields.get("text").filter(|_| node.children.is_empty()) {
        out.push_str(&format!("{text}@{}-{} ", node.span.start_column(), node.span.end_column()));
    }
    node.children.iter().for_each(|child| written(child, out));
}

fn strings(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    interpolated(&shape(text), &mut found);
    found
}

#[test]
fn the_empty_interpolated_string_has_a_start_and_an_end_with_its_own_text() {
    let text = "class A { string M() => $\"\"; }";
    assert_eq!(strings(text), ["〔$\"〕@25-26 〔\"〕@27-27 "]);
}

#[test]
fn it_is_read_wherever_an_expression_stands() {
    let places = [
        "class A { void M() { var x = $\"\"; } }",
        "class A { void M() { F($\"\"); } }",
        "class A { void M() { var x = $\"\".Length; } }",
        "class A { const string S = $\"\"; }",
        "class A { void M(string s = $\"\") { } }",
        "class A { [Obsolete($\"\")] void M() { } }",
        "class A { string P => $\"\"; }",
    ];
    for text in places {
        assert_eq!(strings(text).len(), 1, "{text}");
    }
}

#[test]
fn it_is_read_twice_and_inside_a_hole() {
    assert_eq!(strings("class A { void M() { F($\"\", $\"\"); var x = $\"\" + $\"\"; } }").len(), 4);
    assert_eq!(strings("class A { string M(bool a, string b) => $\"{(a ? $\"\" : b)}\"; }").len(), 2);
    assert_eq!(strings("class A { string M() => $\"{$\"\"}\"; }").len(), 2);
}

#[test]
fn it_is_read_beside_other_repaired_forms() {
    let text = "class A<T> where T : allows ref struct { void M() { int partial = 0; partial = 1; F($\"\"); } }";
    assert_eq!(strings(text).len(), 1);
}

#[test]
fn a_string_with_the_same_characters_is_left_as_written() {
    assert_eq!(strings("class A { string M() => \"$\\\"\\\"\" + \"\"; }"), Vec::<String>::new());
}

#[test]
fn a_broken_file_still_reports_its_own_error() {
    let broken = "class B { void M( }\n";
    let alone = CSharpFrontend::shape_text(broken).expect_err("broken");
    let after = CSharpFrontend::shape_text(&format!("class A {{ string S = $\"\"; }}\n{broken}")).expect_err("broken");
    assert_eq!(after, (alone.0 + 1, alone.1));
}

#[test]
fn many_places_of_every_kind_are_read_together() {
    let classes = [
        "public C(string s0) : base($\"\") { lock (o) { s = $\"\"; } throw new E($\"\"); }",
        "[A($\"\")] public void M(string s = $\"\") { do { s = $\"\"; } while (s != $\"\"); }",
        "void Q() { string L() => $\"\"; string L2(string s = $\"\") => $\"\"; }",
    ];
    for members in classes {
        let text = format!("class C {{ {members} }}");
        assert_eq!(strings(&text).len(), text.matches("$\"\"").count(), "{text}");
    }
}

#[test]
fn the_same_characters_in_a_comment_a_literal_or_a_raw_string_are_not_rewritten() {
    let text = "class A { // $\"\"\n /* $\"\" */ char c = '$'; string v = @\"$\"\"\"; string s = \"$\"; string r = $\"\"\"x\"\"\"; }";
    assert_eq!(strings(text), Vec::<String>::new());
}

#[test]
fn an_empty_interpolated_string_of_utf8_stays_an_error() {
    CSharpFrontend::shape_text("class A { void M() { var x = $\"\"u8; } }").expect_err("no C#");
}

#[test]
fn a_file_with_many_of_them_still_reports_its_own_error() {
    let methods: String = (0..2000).map(|i| format!("void M{i}() {{ F($\"\"); }}\n")).collect();
    let text = format!("class A {{\n{methods}void B( }}\n}}\n");
    let without = text.replace("$\"\"", "\"\" ");
    let expected = CSharpFrontend::shape_text(&without).expect_err("broken");
    assert_eq!(CSharpFrontend::shape_text(&text).expect_err("broken"), expected);
}
