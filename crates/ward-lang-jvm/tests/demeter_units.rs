//! Direct cases of the law-of-demeter check over hand-written type facts.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::law_of_demeter::{finder, need};
use ward_lang_jvm::domain::checks::support::TypedHitCheck;

struct Case<'a> {
    call: &'a str,
    receiver: &'a str,
    result: &'a str,
    shape: &'a str,
    trusted: &'a [&'a str],
    /// Whether the class of the result was read.
    read: bool,
}

const PLAIN: Case<'static> = Case {
    call: "get()",
    receiver: "sample.Other",
    result: "sample.Result",
    shape: "class",
    trusted: &[],
    read: true,
};

/// The messages of `o.<call>.use();` inside a class `A`, given the facts of the case.
fn reported(case: &Case<'_>) -> Vec<String> {
    let chain = format!("o.{}", case.call);
    let text = format!("class A {{\n  void f() {{\n    {chain}.use();\n  }}\n}}\n");
    let end = 4 + chain.len();
    let json = format!(
        r#"{{"3:5-3:5": {{"type": {{"name": "{}"}}, "shape": {{"kind": "{}", "final": false, "supertypes": []}}}},
            "3:5-3:{end}": {{"type": {{"name": "{}"}}{}}}}}"#,
        case.receiver,
        case.shape,
        case.result,
        if case.read { r#", "members": {}"# } else { "" }
    );
    let facts = parse_type_facts(&json).expect("facts");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &text).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let trusted = case
        .trusted
        .iter()
        .map(|pattern| JavaRegex::new(pattern).expect("pattern"))
        .collect();
    let check = TypedHitCheck::new("{value}".to_owned(), need(), finder(trusted));
    check
        .matches_typed(&tree, &unit, &facts)
        .into_iter()
        .map(|hit| hit.message)
        .collect()
}

#[test]
fn a_call_on_the_result_of_a_call_is_reported_with_the_receiver_type() {
    assert_eq!(reported(&PLAIN), vec!["sample.Other"]);
}

#[test]
fn a_result_of_a_class_that_was_not_read_is_left_out() {
    assert!(reported(&Case { read: false, ..PLAIN }).is_empty());
}

#[test]
fn getters_without_arguments_are_trusted_and_with_arguments_are_not() {
    assert!(
        reported(&Case {
            call: "getName()",
            ..PLAIN
        })
        .is_empty()
    );
    assert!(
        reported(&Case {
            call: "isReady()",
            ..PLAIN
        })
        .is_empty()
    );
    assert_eq!(
        reported(&Case {
            call: "getName(1)",
            ..PLAIN
        })
        .len(),
        1
    );
    assert_eq!(
        reported(&Case {
            call: "gettable()",
            ..PLAIN
        })
        .len(),
        1
    );
    assert_eq!(
        reported(&Case {
            call: "get_x()",
            ..PLAIN
        })
        .len(),
        1
    );
}

#[test]
fn builders_platform_types_and_records_are_trusted() {
    assert!(
        reported(&Case {
            result: "sample.Other",
            ..PLAIN
        })
        .is_empty()
    );
    assert!(
        reported(&Case {
            receiver: "java.util.List",
            ..PLAIN
        })
        .is_empty()
    );
    assert!(
        reported(&Case {
            receiver: "javax.x.Y",
            ..PLAIN
        })
        .is_empty()
    );
    assert!(
        reported(&Case {
            result: "java.util.Optional",
            ..PLAIN
        })
        .is_empty()
    );
    assert!(
        reported(&Case {
            shape: "record",
            ..PLAIN
        })
        .is_empty()
    );
}

#[test]
fn a_trusted_pattern_must_match_the_whole_type_name() {
    assert!(
        reported(&Case {
            trusted: &["sample\\..*"],
            ..PLAIN
        })
        .is_empty()
    );
    assert_eq!(
        reported(&Case {
            trusted: &["sample"],
            ..PLAIN
        })
        .len(),
        1
    );
}

#[test]
fn the_own_class_and_unknown_types_are_left_out() {
    assert!(
        reported(&Case {
            receiver: "p.A",
            ..PLAIN
        })
        .is_empty()
    );
    let text = "class A {\n  void f() {\n    o.get().use();\n  }\n}\n";
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, text).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let facts = parse_type_facts("{}").expect("facts");
    let check = TypedHitCheck::new("m".to_owned(), need(), finder(Vec::new()));
    assert!(check.matches_typed(&tree, &unit, &facts).is_empty());
}
