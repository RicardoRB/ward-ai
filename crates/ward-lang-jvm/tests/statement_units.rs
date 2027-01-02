//! Direct cases of the statement finders and of `TypedHitCheck`, beyond what the fixtures cover.

use ward_lang_jvm::domain::checks::concurrency::thread_run;
use ward_lang_jvm::domain::checks::control_flow::control_braces;
use ward_lang_jvm::domain::checks::expressions::boolean_chains;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::FactNeed;
use ward_frontend::infrastructure::java::JavaFrontend;

use ward_lang_jvm::domain::checks::finder_checks::{FindBoxed, Hit, TypedHitCheck};

fn unit(text: &str) -> (SyntaxNode, SourceUnit) {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, text).expect("unit");
    (JavaFrontend.parse(&unit).tree, unit)
}

fn lines(find: &FindBoxed, body: &str) -> Vec<usize> {
    let (tree, unit) = unit(&format!("class A {{\n{body}\n}}\n"));
    find(&tree, &unit)
        .iter()
        .map(|hit| hit.span.start_line())
        .collect()
}

fn values(find: &FindBoxed, body: &str) -> Vec<String> {
    let (tree, unit) = unit(&format!("class A {{\n{body}\n}}\n"));
    find(&tree, &unit)
        .into_iter()
        .map(|hit| hit.value)
        .collect()
}

#[test]
fn bare_bodies_are_found_and_blocks_and_else_if_chains_are_not() {
    let find = control_braces::control_body_braces();
    let body = "void f(boolean a, boolean b) {\n\
        if (a) g();\n\
        if (a) { g(); } else if (b) { g(); }\n\
        if (a) { g(); } else g();\n\
        if (a) g(); else { g(); }\n\
        for (;;) g();\n\
        while (a) { g(); }\n\
        do g(); while (a);\n\
        }";
    assert_eq!(lines(&find, body), vec![3, 5, 6, 7, 9]);
}

#[test]
fn volatile_updates_are_found_only_on_volatile_fields() {
    let find = thread_run::volatile_increment();
    let body = "volatile int a; volatile int a$b; int c;\n\
        void f() {\n\
        a++;\n\
        --a;\n\
        this.a++;\n\
        a$b++;\n\
        c++;\n\
        a = 1;\n\
        x.a++;\n\
        axb++;\n\
        }";
    assert_eq!(lines(&find, body), vec![4, 5, 6, 7]);
    assert!(lines(&find, "int c; void f() { c++; }").is_empty());
    assert!(lines(&find, "private int d; static int e; void f() { d++; e++; }").is_empty());
    assert!(lines(&find, "volatile Counter k; void f() { Counter++; }").is_empty());
}

#[test]
fn logical_chains_are_counted_per_outermost_chain() {
    let body = "boolean f(boolean a, boolean b, boolean c) { return a && b && c; }";
    assert_eq!(values(&boolean_chains::boolean_operators(1), body), vec!["2"]);
    assert!(values(&boolean_chains::boolean_operators(2), body).is_empty());
    let nested = "boolean f(boolean a, boolean b, boolean c) { return a && (b || c); }";
    assert_eq!(values(&boolean_chains::boolean_operators(1), nested), vec!["2"]);
    let lambda = "boolean f(boolean a, boolean b, boolean c) { return a && g(() -> b && c); }";
    assert!(values(&boolean_chains::boolean_operators(1), lambda).is_empty());
    assert_eq!(
        values(&boolean_chains::boolean_operators(0), lambda),
        vec!["1", "1"]
    );
    assert_eq!(values(&boolean_chains::boolean_operators(0), body), vec!["2"]);
    assert_eq!(values(&boolean_chains::boolean_operators(0), nested), vec!["2"]);
    assert!(
        values(
            &boolean_chains::boolean_operators(0),
            "int f(int a) { return a + 1; }"
        )
        .is_empty()
    );
}

#[test]
fn typed_hit_check_reports_only_through_the_typed_path() {
    let find =
        Box::new(|root: &SyntaxNode, _: &UnitTypeFacts| vec![Hit::with(root.span, "x".to_owned())]);
    let check = TypedHitCheck::new("found {value}".to_owned(), FactNeed::none(), find);
    let (tree, unit) = unit("class A {}\n");
    assert!(check.matches(&tree, &unit).is_empty());
    assert!(check.node_kinds().is_empty());
    let found = check.matches_typed(&tree, &unit, &UnitTypeFacts::new(BTreeMap::new()));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].message, "found x");
}
