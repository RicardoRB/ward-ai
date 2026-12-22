//! The `flag-parameter-only-selects-branch` check on small sources: which parameters it reports and which uses,
//! callers and declarations keep it silent.

use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_lang_csharp::domain::FlagParameterCheck;

/// The `line:column` of each reported parameter of `source`.
fn reported(source: &str) -> Vec<String> {
    let unit = SourceUnit::new("a.cs", AnalysisLanguage::CSharp, source).expect("unit");
    let tree = CSharpFrontend.parse(&unit).tree;
    let found = FlagParameterCheck::new(String::new()).project(&BTreeMap::from([("a.cs".to_owned(), tree)]));
    found.iter().filter_map(|m| m.span).map(|s| format!("{}:{}", s.start_line(), s.start_column())).collect()
}

#[test]
fn a_flag_tested_by_an_if_and_passed_as_a_literal_is_reported() {
    let source = "class A {\n  public void M(bool f) { if (f) { } }\n  void U() { M(true); }\n}\n";
    assert_eq!(reported(source), ["2:17"]);
}

#[test]
fn a_negated_flag_in_a_conditional_expression_is_reported_for_a_named_argument() {
    let source = "class A {\n  internal int M(int a, bool f = false) { return !f ? a : 0; }\n  void U() { M(1, f: true); }\n}\n";
    assert_eq!(reported(source), ["2:25"]);
}

#[test]
fn an_else_if_test_counts_as_a_branch_test() {
    let source = "class A {\n  public void M(bool f, int x) { if (x > 1) { } else if (f) { } }\n  void U() { M(false, 2); }\n}\n";
    assert_eq!(reported(source), ["2:17"]);
}

#[test]
fn a_flag_that_is_passed_on_returned_or_combined_is_not_reported() {
    for body in ["return f;", "N(f);", "if (f && true) { }", "if (f == true) { }", "var x = f; if (x) { }", "if (f) { } return f;", "if (-f) { }", "if (~f) { }", "if (f<int>) { }"] {
        let source = format!("class A {{\n  public bool M(bool f) {{ {body} return false; }}\n  bool N(bool g) {{ return g; }}\n  void U() {{ M(true); }}\n}}\n");
        assert!(reported(&source).is_empty(), "{body}");
    }
}

#[test]
fn a_call_that_passes_no_literal_does_not_report() {
    let source = "class A {\n  public void M(bool f) { if (f) { } }\n  void U(bool v) { M(v); M(!v); }\n}\n";
    assert!(reported(source).is_empty());
}

#[test]
fn a_literal_for_another_parameter_does_not_report() {
    let source = "class A {\n  public void M(bool f, bool g) { if (f) { } if (g) { } }\n  void U(bool v) { M(v, true); }\n}\n";
    assert_eq!(reported(source), ["2:25"]);
}

#[test]
fn private_methods_overrides_overloads_and_ref_parameters_are_skipped() {
    let cases = [
        "class A { void M(bool f) { if (f) { } } void U() { M(true); } }",
        "class A : B { public override void M(bool f) { if (f) { } } void U() { M(true); } }",
        "class A { public void M(bool f) { if (f) { } } public void M(int a, bool f) { if (f) { } } void U() { M(true); } }",
        "class A { public void M(ref bool f) { if (f) { } } void U() { var b = true; M(ref b); } }",
        "class A { public bool M(bool f) => f; void U() { M(true); } }",
    ];
    for source in cases {
        assert!(reported(source).is_empty(), "{source}");
    }
}

#[test]
fn test_methods_and_test_classes_are_skipped() {
    let method = "class A { [Fact] public void M(bool f) { if (f) { } } void U() { M(true); } }";
    let class = "[TestClass] class A { public void M(bool f) { if (f) { } } void U() { M(true); } }";
    assert!(reported(method).is_empty());
    assert!(reported(class).is_empty());
}

#[test]
fn a_literal_inside_a_string_or_a_comment_is_not_a_call() {
    let source = "class A {\n  public void M(bool f) { if (f) { } }\n  void U() { var s = \"M(true)\"; /* M(true) */ }\n}\n";
    assert!(reported(source).is_empty());
}

#[test]
fn only_a_plain_bool_parameter_is_a_flag() {
    let cases = [
        "class A { public void M(int n) { if (n) { } } void U() { M(true); } }",
        "class A { public void M(in bool f) { if (f) { } } void U() { M(true); } }",
    ];
    for source in cases {
        assert!(reported(source).is_empty(), "{source}");
    }
}
