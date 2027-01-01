//! The messages and the `else` handling of the C# size checks, `parameter-count` and `nesting-depth`, on small sources.
use super::common;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};

/// The `line:column: message` of each finding of `rule_id` on `source`, with the default options of the rule.
pub fn reported(rule_id: &str, source: &str) -> Vec<String> {
    let rule = common::rules().into_iter().find(|rule| rule.id() == rule_id).expect("the rule");
    let unit = SourceUnit::new("a.cs", AnalysisLanguage::CSharp, source).expect("unit");
    let engine = common::engine();
    let result = engine.0.run(std::slice::from_ref(&unit), &engine.1, std::slice::from_ref(&rule));
    assert!(result.execution_errors().is_empty() && result.not_run().is_empty(), "{rule_id} did not run");
    let mut found: Vec<String> = result.findings().iter().map(|finding| format!("{}:{}: {}", finding.line().unwrap_or(0), finding.column().unwrap_or(0), finding.message())).collect();
    found.sort();
    found
}

/// A method whose body nests `levels` statements of `inner` inside `if (a) { ... }` blocks, one level each.
fn nested(levels: usize, inner: &str) -> String {
    let open = "if (a) {\n".repeat(levels);
    let close = "}\n".repeat(levels);
    format!("class A {{\n  void M(bool a) {{\n{open}{inner}\n{close}  }}\n}}\n")
}

#[test]
fn a_method_over_the_limit_reports_its_count_and_the_limit_in_the_message() {
    let source = "class A {\n  void M(int a, int b, int c, int d, int e, int f, int g, int h, int i) { }\n}\n";
    assert_eq!(reported("ward:csharp/parameter-count", source), ["2:3: declaration has 9 parameters; the limit is 7"]);
}

#[test]
fn a_statement_over_the_limit_reports_its_depth_and_the_limit_in_the_message() {
    let source = nested(4, "if (a) { }");
    assert_eq!(reported("ward:csharp/nesting-depth", &source), ["7:1: statement is nested 5 deep; the limit is 4"]);
}

#[test]
fn a_statement_that_is_the_body_of_an_else_opens_a_level_but_an_else_if_does_not() {
    for statement in ["while (a) { }", "for (;;) { }", "foreach (var x in new int[0]) { }", "switch (1) { }", "do { } while (a);"] {
        let source = nested(3, &format!("if (a) {{ }} else {statement}"));
        let found = reported("ward:csharp/nesting-depth", &source);
        assert_eq!(found.len(), 1, "{statement}: {found:?}");
        assert!(found[0].ends_with("statement is nested 5 deep; the limit is 4"), "{statement}: {found:?}");
    }
    let chain = nested(3, "if (a) { } else if (a) { } else if (a) { }");
    assert!(reported("ward:csharp/nesting-depth", &chain).is_empty());
    let nested_in_chain = nested(3, "if (a) { } else if (a) { while (a) { } }");
    assert_eq!(reported("ward:csharp/nesting-depth", &nested_in_chain).len(), 1);
}
