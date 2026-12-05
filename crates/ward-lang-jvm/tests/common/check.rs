//! Runs a whole check over a rule fixture and its type facts.
use crate::fixtures::{expected, fixture};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_frontend::infrastructure::java::JavaFrontend;

/// Asserts that `check` reports exactly the expected positions of `rule` with its facts.
pub fn assert_check(rule: &str, check: &dyn ward_analysis_engine::domain::check::RuleCheck) {
    let source = fixture(rule, "violating.java").expect("violating fixture");
    let json = fixture(rule, "types.json").unwrap_or_else(|| "{}".to_owned());
    let facts = parse_type_facts(&json).expect("facts");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let mut got: Vec<String> = check
        .matches_typed(&tree, &unit, &facts)
        .iter()
        .filter_map(|m| m.span.as_ref())
        .map(|span| format!("{}:{}", span.start_line(), span.start_column()))
        .collect();
    got.sort();
    let mut want = expected(rule);
    want.sort();
    assert_eq!(got, want, "{rule}");
}
