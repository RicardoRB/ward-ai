//! Metric rules, the body format of the Python rules: `measure=...; node=...; max=...; message=...`.
use super::common::{FixedFrontend, branch, engine, leaf, support, unit};
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage::Python;
use ward_analysis_api::domain::ir::{AnalysisSeverity, SyntaxNode};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};

fn rule(body: &str) -> RuleDefinition {
    RuleDefinition::new(
        "ward:python/x",
        [Python],
        RuleCapability::Syntax,
        AnalysisSeverity::Warning,
        body,
    )
    .expect("rule")
}

fn reported(body: &str, tree: SyntaxNode) -> Vec<String> {
    let frontend = Arc::new(FixedFrontend::default().with("a.py", tree, vec![]));
    let result = engine().run(
        &[unit("a.py", Python, "x\n")],
        &[support(Python, &frontend)],
        &[rule(body)],
    );
    assert!(result.execution_errors().is_empty(), "{:?}", result.execution_errors());
    result
        .findings()
        .iter()
        .map(|f| format!("{}:{}", f.line().unwrap_or(0), f.message()))
        .collect()
}

/// `def <name>(<params>)` over lines 1 to `last`.
fn funcdef(name: &str, params: &[&str], last: usize) -> SyntaxNode {
    let items = params
        .iter()
        .map(|p| branch("param", vec![leaf("NAME", p, 1, 5)]))
        .collect();
    let mut children = vec![leaf("NAME", name, 1, 5)];
    if !params.is_empty() {
        children.push(branch("parameters", items));
    }
    children.push(leaf("NAME", "pass", last, 1));
    branch("funcdef", children)
}

fn file(children: Vec<SyntaxNode>) -> SyntaxNode {
    branch("file_input", children)
}

#[test]
fn a_node_longer_than_the_limit_is_reported_with_its_name() {
    let body = "measure=lines; node=funcdef; name=NAME; max=3; message={name} has {value} lines, limit {max}";
    assert_eq!(reported(body, file(vec![funcdef("long", &[], 5)])), vec!["1:long has 5 lines, limit 3"]);
    assert!(reported(body, file(vec![funcdef("short", &[], 3)])).is_empty());
}

#[test]
fn a_method_does_not_count_its_receiver() {
    let body = "measure=parameters; node=funcdef; name=NAME; path=parameters/param; receivers=self,cls; max=1; message={name}:{value}";
    let method = branch("classdef", vec![leaf("NAME", "C", 1, 1), funcdef("m", &["self", "a"], 2)]);
    assert!(reported(body, file(vec![method])).is_empty());
    assert_eq!(reported(body, file(vec![funcdef("f", &["self", "a"], 2)])), vec!["1:f:2"]);
}

#[test]
fn decision_points_count_kinds_and_tokens_but_not_nested_scopes() {
    let body = "measure=decision-points; node=funcdef; name=NAME; decisions=if_stmt,expr>and; nested=funcdef; max=1; message={name}:{value}";
    let and = SyntaxNode {
        fields: [("text".to_owned(), "and".to_owned())].into(),
        ..leaf("and", "and", 3, 1)
    };
    let expr = branch("expr", vec![leaf("NAME", "a", 3, 1), and]);
    let inner = funcdef("inner", &[], 5);
    let outer = branch(
        "funcdef",
        vec![leaf("NAME", "f", 1, 5), branch("if_stmt", vec![leaf("NAME", "x", 2, 1)]), expr, inner],
    );
    assert_eq!(reported(body, file(vec![outer])), vec!["1:f:3"]);
}

#[test]
fn names_are_checked_against_the_style_of_their_target() {
    let body = "measure=identifier-case; node=funcdef:snake,classdef:cap; name=NAME; exempt-names=setUp; message={name} should be {expected}";
    let class = |name: &str| branch("classdef", vec![leaf("NAME", name, 1, 7)]);
    assert_eq!(
        reported(body, file(vec![funcdef("BadName", &[], 2), class("bad_class")])),
        vec!["1:BadName should be snake_case", "1:bad_class should be CapWords"]
    );
    let fine = vec![funcdef("good_name", &[], 2), funcdef("setUp", &[], 2), funcdef("__init__", &[], 2), funcdef("_", &[], 2), class("Good")];
    assert!(reported(body, file(fine)).is_empty());
}

#[test]
fn an_assignment_is_named_by_its_target_and_a_type_alias_is_exempt() {
    let body = "measure=identifier-case; node=expr_stmt:snake-or-upper; exempt-type-aliases=true; message={name} should be {expected}";
    let assign = |target: &str, value: &str| {
        branch("expr_stmt", vec![leaf("NAME", target, 1, 1), leaf("=", "=", 1, 3), leaf("NAME", value, 1, 5)])
    };
    assert_eq!(
        reported(body, file(vec![assign("BadName", "1"), assign("Alias", "list[int]"), assign("GOOD_NAME", "1"), assign("a.b", "1")])),
        vec!["1:BadName should be snake_case or UPPER_SNAKE_CASE"]
    );
}

#[test]
fn an_exempt_ancestor_path_is_not_measured() {
    let body = "measure=lines; node=funcdef; max=0; exempt=suite/classdef; message=long";
    let nested = branch("classdef", vec![branch("suite", vec![funcdef("m", &[], 2)])]);
    assert!(reported(body, file(vec![nested])).is_empty());
    assert_eq!(reported(body, file(vec![funcdef("f", &[], 2)])), vec!["1:long"]);
}

#[test]
fn a_body_that_is_not_a_metric_rule_does_not_compile() {
    for body in [
        "measure=lines; node=funcdef",
        "measure=bogus; node=funcdef; message=m",
        "measure=lines; node=funcdef:bogus; message=m",
        "measure=lines; node=funcdef; max=many; message=m",
        "measure=lines node=funcdef",
    ] {
        let frontend = Arc::new(FixedFrontend::default().with("a.py", file(vec![leaf("NAME", "x", 1, 1)]), vec![]));
        let result = engine().run(&[unit("a.py", Python, "x\n")], &[support(Python, &frontend)], &[rule(body)]);
        assert_eq!(result.execution_errors().len(), 1, "{body}");
    }
}
