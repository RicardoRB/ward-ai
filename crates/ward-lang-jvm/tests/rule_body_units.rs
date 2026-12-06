//! Rules that a TOML change fixed: the check is built from the shipped rule body and run on inline
//! sources, so a regression of the rule text fails here and not only on the fixtures (#1079).

use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{RuleBody, RuleFile, forbidden_node};
use ward_analysis_engine::domain::check::{ModifierTable, RuleCheck};
use ward_frontend::infrastructure::java::JavaFrontend;

/// The lines `check` reports on `source`, where `check` is the `forbidden-node` check of the rule
/// `id` in the rule file `file`.
fn forbidden_lines(file: &str, id: &str, source: &str) -> Vec<usize> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ward-lang-jvm/src/main/resources/rules/java")
        .join(file);
    let text = fs::read_to_string(&path).expect("rule file");
    let rule = RuleFile::read(file, &text)
        .expect("valid rule file")
        .into_iter()
        .find(|rule| rule.id() == id)
        .expect("rule");
    let body = RuleBody::parse(rule.body()).expect("body");
    let check = forbidden_node(&body, ModifierTable::none())
        .expect("forbidden-node");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    check
        .matches(&tree, &unit)
        .iter()
        .filter_map(|hit| hit.span.map(|span| span.start_line()))
        .collect()
}

#[test]
fn min_value_is_reported_only_in_compare_methods() {
    let rule = "ward:java/co-compareto-results-min-value";
    let file = "spotbugs-bad-practice.toml";
    let class = |method: &str| {
        format!("class A {{\n int {method}(A o) {{\n return Integer.MIN_VALUE;\n }}\n}}\n")
    };
    assert_eq!(forbidden_lines(file, rule, &class("compareTo")), [3]);
    assert_eq!(forbidden_lines(file, rule, &class("compare")), [3]);
    assert!(forbidden_lines(file, rule, &class("offset")).is_empty());
}
