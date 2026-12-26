//! A rule whose decision rests on a type reports nothing when the file has no type facts (#681;
//! partial type facts stay silent). Every Rust rule of capability `Types` runs its violating fixture
//! with no project, so no fact is known, and finds nothing. A rule of `SYNTACTIC` decides its plain
//! cases on what the file writes: it still finds some of its `expected.txt`, and nothing else.
use super::common::{engine, repository, rules};
use std::fs;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_analysis_engine::domain::rule::RuleCapability;
use ward_lang_rust::application::checks::rust_providers;

/// The `Types` rules whose first fixture needs no type: bounds written as literals, and a child that
/// its own function never waits for. Facts only add the cases of their other fixtures.
const SYNTACTIC: [&str; 2] = ["ward:rust/manual-clamp", "ward:rust/zombie-processes"];

#[test]
fn a_rust_types_rule_reports_nothing_when_no_type_is_known() {
    let engine = engine(CheckRegistry::new(rust_providers()).expect("registry"));
    let typed: Vec<_> = rules().into_iter().filter(|rule| rule.capability() == RuleCapability::Types).collect();
    assert!(!typed.is_empty());
    let mut failures = Vec::new();
    for rule in &typed {
        let name = rule.id().strip_prefix("ward:").expect("ward id");
        let folder = repository().join("testdata/rules").join(name);
        let text = fs::read_to_string(folder.join("violating.rs")).expect("violating fixture");
        let unit = SourceUnit::new("violating.rs", AnalysisLanguage::Rust, &text).expect("unit");
        let result = engine.0.run(std::slice::from_ref(&unit), &engine.1, std::slice::from_ref(rule));
        let found: Vec<_> = result.findings().iter().filter(|f| f.rule_id() == rule.id()).collect();
        let expected = if SYNTACTIC.contains(&rule.id()) { fs::read_to_string(folder.join("expected.txt")).expect("expected findings") } else { String::new() };
        let places: Vec<String> = found.iter().map(|f| format!("{}:{}", f.line().unwrap_or(0), f.column().unwrap_or(0))).collect();
        let expected: Vec<&str> = expected.lines().collect();
        if places.is_empty() != expected.is_empty() || places.iter().any(|place| !expected.contains(&place.as_str())) {
            failures.push(format!("{}: {places:?} with no type facts", rule.id()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
