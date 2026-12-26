//! Contextual keywords are ordinary names where the C# grammar gives them no other meaning, and a
//! file that does not parse is reported at the first token the parser could not accept.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::csharp::CSharpFrontend;

/// The contextual keywords of the issue that can be a name anywhere a name is allowed.
const KEYWORDS: [&str; 17] = [
    "partial", "required", "with", "record", "init", "file", "scoped", "value", "var", "nameof", "when", "and", "or",
    "not", "managed", "unmanaged", "args",
];

fn shape(text: &str) -> SyntaxNode {
    match CSharpFrontend::shape_text(text) {
        Ok(tree) => tree,
        Err(at) => panic!("{text} does not parse: syntax error at {at:?}"),
    }
}

/// The text of every `identifier` node of the tree, that of its tokens joined.
fn identifiers(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.kind == "identifier" {
        let mut tokens = String::new();
        tokens_of(node, &mut tokens);
        out.push(tokens);
    }
    for child in &node.children {
        identifiers(child, out);
    }
}

fn tokens_of(node: &SyntaxNode, out: &mut String) {
    if node.children.is_empty() {
        out.push_str(node.fields.get("text").map_or("", String::as_str));
    }
    for child in &node.children {
        tokens_of(child, out);
    }
}

/// Parses `text` and asserts that `name` is an identifier of the tree, written as in the source.
fn assert_named(text: &str, name: &str) {
    let mut found = Vec::new();
    identifiers(&shape(text), &mut found);
    assert!(found.iter().any(|f| f == name), "{name} is not an identifier of {text}: {found:?}");
}

fn each_keyword(template: &str) {
    for keyword in KEYWORDS {
        assert_named(&template.replace("KW", keyword), keyword);
    }
}

#[test]
fn a_contextual_keyword_is_a_local_name_in_every_statement_form() {
    let forms = [
        "class A { void M(int[] items) { int KW = 0; KW = items.Length; KW++; KW += 2; KW--; } }",
        "class A { void M() { int KW = 0; var s = KW.ToString(); F(KW); KW.Add(1); KW(); KW[0] = 1; KW?.Add(2); } }",
        "class A { void M() { var KW = 0; var t = KW switch { 0 => \"a\", _ => \"b\" }; } }",
        "class A { void M() { int KW = 0; KW ??= 1; KW: ; var o = new T { KW = 1 }; F(KW: 1); } }",
        "class A { void M(object o) { foreach (var KW in o) { } using (var KW = F()) { } if (o is int KW) { } F(out var KW); } }",
        "class A { void M() { List<int> KW = new(); string s = $\"{KW}\"; var u = nameof(KW); } }",
    ];
    for form in forms {
        each_keyword(form);
    }
}

#[test]
fn a_contextual_keyword_is_a_name_in_top_level_statements() {
    each_keyword("int KW = 0;\nKW = items.Length;\nKW++;\nKW.Add(1);\nvar x = KW switch { 0 => \"a\", _ => \"b\" };\n");
    each_keyword("var KW = n switch { 0 => \"a\", _ => \"b\" };\nF(KW);\n");
}

#[test]
fn a_contextual_keyword_is_a_parameter_name() {
    each_keyword("class A { void Collect(List<string> KW) { KW.Add(\"x\"); } }");
    each_keyword("class A { void M(int a, ref int KW, params int[] other) { KW = a; } }");
    each_keyword("class A { void M() { Func<int, int> f = (int KW) => KW + 1; Func<int, int> g = KW => KW; } }");
    each_keyword("class A { A(string KW) { this.field = KW; } }");
}

#[test]
fn a_contextual_keyword_is_a_field_name() {
    each_keyword("class A { int KW; private static string KW2 = \"\"; void M() { KW = 1; this.KW = KW; } }");
    each_keyword("class A { public List<int> KW = new(); void M() { KW.Add(1); KW = null; } }");
}

#[test]
fn a_contextual_keyword_is_a_property_name() {
    each_keyword("class A { public int KW { get; set; } void M() { var z = this.KW; KW = 2; KW++; } }");
    each_keyword("class A { public required int KW { get; init; } public int Other => KW; }");
}

#[test]
fn a_contextual_keyword_keeps_its_spelling_in_the_tree() {
    let mut found = Vec::new();
    identifiers(&shape("class A { void M() { partial = 1; required.Add(2); var with = 3; } }"), &mut found);
    for name in ["partial", "required", "with"] {
        assert!(found.iter().any(|f| f == name), "{name}: {found:?}");
    }
    assert!(["Partial", "Required", "With"].iter().all(|renamed| !found.iter().any(|f| f == renamed)), "{found:?}");
}

#[test]
fn the_keyword_uses_of_the_same_words_still_parse_as_keywords() {
    let kept = [
        "public partial class A { partial void M(); }",
        "class A { public required int X { get; init; } }",
        "record struct P(int X); record R(string Name);",
        "class A { object M(object a) => a with { }; }",
        "class A { bool M(object o) => o is int and > 1 or < -1; }",
        "class A { bool M(object o) => o is not null; }",
    ];
    for text in kept {
        shape(text);
    }
}

fn position_of(text: &str) -> (usize, usize) {
    CSharpFrontend::shape_text(text).expect_err("a syntax error")
}

#[test]
fn a_syntax_error_is_reported_at_the_first_token_the_parser_could_not_accept() {
    // (source, 1-based line and column of the token that cannot be accepted)
    let cases = [
        ("class A {\n  int a;\n  void M() {\n    int x = 1 2;\n    return;\n  }\n}\n", (4, 15)),
        ("class A {\n  int x = 1;\n  42;\n  void M() {}\n}\n", (3, 3)),
        ("class A {\n  void M() {\n    foo bar baz;\n  }\n}\n", (3, 13)),
        ("using System;\n\nclass A {\n  void M() {\n    int x = 1;\n  }\n}\n}\n", (8, 1)),
        ("using System;\n\nnamespace N {\n  class A {\n  }\n  }\n}\n", (7, 1)),
    ];
    for (text, expected) in cases {
        assert_eq!(position_of(text), expected, "{text}");
    }
}

#[test]
fn a_syntax_error_that_wraps_the_whole_file_is_not_reported_at_the_start_of_the_file() {
    let text = "class A {\n  void M() { if (x { } }\n  void N() {}\n}\n";
    let (line, column) = position_of(text);
    assert_eq!((line, column), (2, 20), "{text}");
}

#[test]
fn a_file_that_still_fails_after_a_name_is_accepted_is_reported_at_the_later_error() {
    let text = "class A {\n  void M() {\n    partial = 1;\n    int x = 1 2;\n  }\n}\n";
    assert_eq!(position_of(text), (4, 15), "{text}");
}

#[test]
fn the_syntax_finding_of_a_broken_file_carries_the_position() {
    let unit = SourceUnit::new("m.cs", AnalysisLanguage::CSharp, "class A {\n  int x = 1;\n  42;\n}\n").unwrap();
    let parsed = CSharpFrontend.parse(&unit);
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].rule_id(), "syntax");
    assert_eq!(parsed.diagnostics[0].line(), Some(3));
    assert_eq!(parsed.diagnostics[0].column(), Some(3));
}

#[test]
fn an_error_after_a_skipped_token_is_reported_at_that_token_not_at_the_nested_error() {
    assert_eq!(position_of("class A { void M() { if (x { } } }"), (1, 28));
}

#[test]
fn a_syntax_error_sits_on_the_first_token_that_is_not_accepted() {
    let cases = [
        ("class A { void M() { int x = ; } }", ";"),
        ("class A { void M(int x) { if (x { } } }", "{ }"),
        ("class A { void M() { var y = 1 + ; } }", ";"),
        ("class A { void M() { F(1,); } }", ");"),
        ("class A { void M() { F(1; } }", ";"),
        ("class A { void M() { int x = 1 int y = 2; } }", "int y"),
        ("class A { void M() { var y = a. ; } }", ";"),
        ("class A { void M() { return } }", "} }"),
        ("class A { void M() { x = 1 ] ; } }", "]"),
        ("class A { void M() { int x = /* c; */ ; } }", "; }"),
    ];
    for (text, rejected) in cases {
        assert_eq!(position_of(text), (1, text.rfind(rejected).unwrap() + 1), "{text}");
    }
}

#[test]
fn await_is_a_name_outside_async_code() {
    let forms = [
        "class A { void M() { int await = 1; await = 3; await += 3; await++; await.ToString(); await ??= 2; } }",
        "class A { void M(int await) { F(await, 2); if (await > 0) { } var y = await + 1; var z = await; return; } }",
        "class A { void M() { F(await => await); var s = $\"{await}\"; var b = await is int; var c = await != 1; } }",
        "class A { void M() { foreach (var await in xs) { F(await); } F(await: 1); } }",
    ];
    for form in forms {
        assert_named(form, "await");
    }
    shape("class A { async Task M() { await F(); await (a ?? b); await this.T; await new T(); await using var x = y; partial = 1; } }");
}

#[test]
fn a_tuple_typed_member_after_a_modifier_keeps_its_keyword_beside_a_keyword_name() {
    let members = [
        "public required (int, int) P;",
        "public required (int A, int B)? Q { get; set; }",
        "public required (int, List<(int, int)>)[] R { get; set; }",
        "public partial (int, int) S();",
    ];
    for member in members {
        let text = format!("partial class A {{ {member} void M(List<string> required) {{ required.Add(\"x\"); int partial = 0; partial = 2; partial(partial, 1); }} }}");
        shape(&text);
    }
}

#[test]
fn a_rewrite_that_breaks_the_file_earlier_does_not_replace_the_first_error() {
    // The `allows` before the line break and the `ref struct` after it read as one anti-constraint,
    // so the retried text turns the declaration into a comment and fails earlier than the original.
    let text = "// allows\nref struct S { int x; }\nclass A {\n  void M() {\n    int y = 1 2;\n  }\n}\n";
    assert_eq!(position_of(text), (5, 15));
}

#[test]
fn comments_before_the_rejected_token_are_passed_over_and_the_end_of_a_file_names_its_last_character() {
    let cases = [
        ("class A { void M() {\n  int x = // ;\n  ;\n} }", (3, 3)),
        ("class A { void M() {\n  int x = /* ;\n ; */ ;\n} }", (3, 7)),
        ("class A { void M() { int x = /**/ /**/ ; } }", (1, 40)),
        ("class A {\n  void M() {\n\n\n", (2, 12)),
    ];
    for (text, expected) in cases {
        assert_eq!(position_of(text), expected, "{text}");
    }
}
