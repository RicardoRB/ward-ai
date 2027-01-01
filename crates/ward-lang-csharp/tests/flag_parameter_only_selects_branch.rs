//! The `flag-parameter-only-selects-branch` check on small sources: which parameters it reports and which uses,
//! callers and declarations keep it silent.

use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;
use ward_lang_csharp::domain::FlagParameterCheck;

/// The `line:column` of each reported parameter of `source`.
fn reported(source: &str) -> Vec<String> {
    reported_in(&[("a.cs", source)])
}

fn reported_in(files: &[(&str, &str)]) -> Vec<String> {
    let trees = files.iter().map(|(path, source)| {
        let unit = SourceUnit::new(*path, AnalysisLanguage::CSharp, *source).expect("unit");
        ((*path).to_owned(), CSharpFrontend.parse(&unit).tree)
    });
    let trees = trees.collect::<BTreeMap<_, _>>();
    let check = FlagParameterCheck::new(String::new());
    let found = check.project(&trees);
    assert_eq!(joined_from_summaries(&check, &trees), found, "the summaries of the files give what their trees give");
    found.iter().filter_map(|m| m.span).map(|s| format!("{}:{}", s.start_line(), s.start_column())).collect()
}

/// The matches over the summary of each file, as a warm run of the engine finds them.
fn joined_from_summaries(check: &FlagParameterCheck, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
    let summaries = check.summaries().expect("the check reads summaries");
    let kept: BTreeMap<String, String> = trees.iter().map(|(path, root)| (path.clone(), summaries.summarize(root))).collect();
    assert!(kept.values().all(|summary| summaries.is_readable(summary)), "{kept:?}");
    summaries.join(&kept)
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
    for body in ["return f;", "N(f);", "var y = f && true;", "if (N(f || true)) { }", "if ((f && true) == true) { }", "if (f == true) { }", "var x = f; if (x) { }", "if (f) { } return f;", "if (-f) { }", "if (~f) { }", "if (f<int>) { }"] {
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
        "class A { public void M(bool f) { if (f) { } } public void M(bool g, int a = 0) { } void U() { M(true); } }",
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

#[test]
fn a_flag_combined_with_another_condition_still_selects_a_branch() {
    for test in ["if (f && x > 0) { }", "if (x > 0 || !f) { }", "if ((x > 0 || f) && x < 9) { }", "var y = f && x > 0 ? 1 : 2;"] {
        let source = format!("class A {{\n  public void M(bool f, int x) {{ {test} }}\n  void U() {{ M(true, 1); }}\n}}\n");
        assert_eq!(reported(&source), ["2:17"], "{test}");
    }
}

/// A public `bool` flag declared by `member` in `namespace Lib`, and a caller in `namespace App`.
fn across(member: &str, usings: &str, call: &str) -> Vec<String> {
    let lib = format!("namespace Lib {{ public class T {{ {member} }} }}\n");
    let app = format!("{usings}\nnamespace App {{ class U {{ void V(Lib.T q, T? n) {{ {call} }} }} }}\n");
    reported_in(&[("lib.cs", &lib), ("app.cs", &app)])
}

#[test]
fn a_call_that_resolves_to_the_declaring_type_is_followed() {
    let instance = "public void M(bool f) { if (f) { } }";
    let stat = "public static void S(bool f) { if (f) { } }";
    let ctor = "public T(bool f) { if (f) { } }";
    let cases = [
        (instance, "", "q.M(true);"),
        (instance, "using Lib;", "n?.M(true);"),
        (instance, "", "new Lib.T().M(true);"),
        (stat, "", "Lib.T.S(true);"),
        (stat, "", "global::Lib.T.S(true);"),
        (stat, "using static Lib.T;", "S(true);"),
        (ctor, "using Lib;", "var t = new T(true);"),
        (ctor, "", "Lib.T t = new(false);"),
    ];
    for (member, usings, call) in cases {
        assert_eq!(across(member, usings, call).len(), 1, "{usings} {call}");
    }
}

#[test]
fn a_call_that_does_not_resolve_to_the_declaring_type_is_not_followed() {
    let instance = "public void M(bool f) { if (f) { } }";
    let stat = "public static void S(bool f) { if (f) { } }";
    let ctor = "public T(bool f) { if (f) { } }";
    let cases = [
        (instance, "", "n?.M(true);"),
        (instance, "using Other;", "n?.M(true);"),
        (stat, "", "T.S(true);"),
        (stat, "", "Other.T.S(true);"),
        (stat, "", "S(true);"),
        (ctor, "using Lib;", "var t = new Other.T(true);"),
        (ctor, "using Lib;", "Use(new(true));"),
        (instance, "", "new Other.T().M(true);"),
        (stat, "using static Other.T;", "S(true);"),
    ];
    for (member, usings, call) in cases {
        assert!(across(member, usings, call).is_empty(), "{usings} {call}");
    }
}

#[test]
fn an_overload_that_can_take_the_call_keeps_it_silent() {
    let both = "public void M(bool f) { if (f) { } } public void M(object o) { }";
    assert!(across(both, "using Lib;", "n.M(true);").is_empty());
    let other = "public void M(bool f) { if (f) { } } public void M(string s) { }";
    assert_eq!(across(other, "using Lib;", "n.M(true);").len(), 1);
}

#[test]
fn a_constructor_is_reached_through_this_and_base() {
    let chained = "class A { public A(bool f) { if (f) { } } public A() : this(true) { } }";
    let inherited = "class A { public A(bool f) { if (f) { } } } class B : A { public B() : base(true) { } }";
    let primary = "class A { public A(bool f) { if (f) { } } } class B() : A(true) { }";
    for source in [chained, inherited, primary] {
        assert_eq!(reported(source).len(), 1, "{source}");
    }
    let unrelated = "class A { public A(bool f) { if (f) { } } } class B : C { public B() : base(true) { } }";
    assert!(reported(unrelated).is_empty());
}

#[test]
fn a_static_import_is_hidden_by_a_member_of_the_calling_type() {
    let lib = "namespace Lib { public class T { public static void S(bool f) { if (f) { } } } }\n";
    let app = "using static Lib.T;\nnamespace App { class U { void S(int x) { } void V() { S(true); } } }\n";
    assert!(reported_in(&[("lib.cs", lib), ("app.cs", app)]).is_empty());
}

#[test]
fn only_the_protected_dispose_of_the_dispose_pattern_is_skipped() {
    for name in ["Dispose", "DisposeAsync"] {
        let source = format!("class A {{ protected virtual void {name}(bool f) {{ if (f) {{ }} }} void U() {{ {name}(true); }} }}");
        assert!(reported(&source).is_empty(), "{name}");
    }
    let near = [
        "class A { public void Dispose(bool f) { if (f) { } } void U() { Dispose(true); } }",
        "class A { protected void Close(bool f) { if (f) { } } void U() { Close(true); } }",
        "class A { protected void Dispose(bool f, int n) { if (f) { } } void U() { Dispose(true, 1); } }",
    ];
    for source in near {
        assert_eq!(reported(source).len(), 1, "{source}");
    }
}

#[test]
fn a_call_on_a_value_whose_type_is_not_written_counts_when_its_file_declares_the_name_once() {
    let source = "class A {\n  public void M(bool f) { if (f) { } }\n  A Next() => this;\n  void U() { Next().M(true); }\n}\n";
    assert_eq!(reported(source), ["2:17"]);
}

#[test]
fn an_overload_that_requires_more_arguments_than_the_call_passes_is_not_a_rival() {
    let members = "public void M(bool f) { if (f) { } } public void M(bool g, int x) { }";
    assert_eq!(across(members, "using Lib;", "n.M(true);").len(), 1);
}

#[test]
fn optional_parameters_may_be_left_out_or_passed() {
    let members = "public void M(bool f, int x = 0, int y = 0) { if (f) { } }";
    for call in ["n.M(true);", "n.M(true, 1);", "n.M(true, 1, 2);"] {
        assert_eq!(across(members, "using Lib;", call).len(), 1, "{call}");
    }
}

#[test]
fn a_params_parameter_takes_any_number_of_further_arguments() {
    let member = "public void M(bool f, params int[] rest) { if (f) { } }";
    for call in ["n.M(true);", "n.M(true, 1, 2);"] {
        assert_eq!(across(member, "using Lib;", call).len(), 1, "{call}");
    }
}

#[test]
fn a_using_of_a_namespace_whose_name_begins_with_static_imports_its_types() {
    let lib = "namespace statics { public class T { public void M(bool f) { if (f) { } } } }\n";
    let app = "using statics;\nnamespace App { class U { void V(T t) { t.M(true); } } }\n";
    assert_eq!(reported_in(&[("lib.cs", lib), ("app.cs", app)]).len(), 1);
}

#[test]
fn each_namespace_block_of_a_file_is_the_namespace_of_its_own_calls() {
    let lib = "namespace Lib { public class T { public void M(bool f) { if (f) { } } } }\n";
    let app = "namespace Lib { class U { void V(T t) { t.M(true); } } }\nnamespace Other { class W { } }\n";
    assert_eq!(reported_in(&[("lib.cs", lib), ("app.cs", app)]).len(), 1);
}

#[test]
fn a_static_import_reaches_a_call_from_the_global_namespace() {
    let lib = "namespace Lib { public class T { public static void S(bool f) { if (f) { } } } }\n";
    let app = "using static Lib.T;\nclass U { void V() { S(true); } }\n";
    assert_eq!(reported_in(&[("lib.cs", lib), ("app.cs", app)]).len(), 1);
}

/// A bare `S(true)` under `using static Lib.T` in a class whose base `base` the project does not declare.
fn imported_under(base: &str) -> Vec<String> {
    let lib = "namespace Lib { public class T { public static void S(bool f) { if (f) { } } } }\n";
    let app = format!("using static Lib.T;\nnamespace App {{ class U : {base} {{ void V() {{ S(true); }} }} }}\n");
    reported_in(&[("lib.cs", lib), ("app.cs", &app)])
}

#[test]
fn an_unknown_interface_cannot_hide_a_static_import() {
    assert_eq!(imported_under("IDisposable").len(), 1);
}

#[test]
fn an_unknown_base_class_may_hide_a_static_import() {
    for base in ["Base", "Item", "UIElement"] {
        assert!(imported_under(base).is_empty(), "{base}");
    }
}

#[test]
fn a_call_through_a_pointer_to_the_enclosing_struct_reaches_it() {
    let lib = "public partial struct T { public void M(bool f) { if (f) { } } }\n";
    let app = "public partial struct T { unsafe void V(T* other) { other->M(true); } }\n";
    assert_eq!(reported_in(&[("lib.cs", lib), ("app.cs", app)]).len(), 1);
}

#[test]
fn a_call_through_a_pointer_to_another_struct_does_not_reach_the_enclosing_one() {
    let lib = "public partial struct T { public void M(bool f) { if (f) { } } }\n";
    let app = "public struct Other { public void M(bool g) { } }\npublic partial struct T { unsafe void V(Other* other) { other->M(true); } }\n";
    assert!(reported_in(&[("lib.cs", lib), ("app.cs", app)]).is_empty());
}
