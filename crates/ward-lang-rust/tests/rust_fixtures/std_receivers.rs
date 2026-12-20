//! The rules that suggest a method of the standard library read the type of the receiver (#1327): they report
//! only where the standard method is the one that applies, say so with high certainty, and name the method the
//! type has.
use super::common::{engine, rules};
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_lang_rust::application::checks::rust_providers;

/// The line, message and certainty of each finding that `rule` reports on the crate root `source`.
fn findings(rule: &str, source: &str) -> Vec<(usize, String, Certainty)> {
    let engine = engine(CheckRegistry::new(rust_providers()).expect("registry"));
    let units = vec![SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, source).expect("unit")];
    let frontends: Vec<_> = engine.1.iter().map(|support| support.for_units(&units, &Default::default(), &std::sync::Arc::new(ward_analysis_api::domain::port::WorkLimit::serial()))).collect();
    let definition: Vec<_> = rules().into_iter().filter(|r| r.id() == format!("ward:rust/{rule}")).collect();
    assert_eq!(definition.len(), 1, "{rule} is a bundled rule");
    let result = engine.0.run(&units, &frontends, &definition);
    result.findings().iter().map(|f| (f.line().unwrap_or(0), f.message().to_owned(), f.certainty())).collect()
}

#[test]
fn a_membership_test_names_the_method_the_receiver_type_has() {
    let source = "use std::collections::{BTreeSet, HashMap};\n\
        pub fn f(map: &HashMap<u8, u8>, set: &BTreeSet<u8>, items: &[u8]) -> bool {\n\
        map.get(&1).is_some()\n\
        && set.get(&1).is_none()\n\
        && items.get(1).is_some()\n\
        }\n";
    let found = findings("unnecessary-get-then-check", source);
    let lines: Vec<usize> = found.iter().map(|(line, _, _)| *line).collect();
    assert_eq!(lines, [3, 4, 5]);
    assert!(found[0].1.contains("contains_key"), "{}", found[0].1);
    assert!(found[1].1.contains("contains") && !found[1].1.contains("contains_key"), "{}", found[1].1);
    assert!(found[2].1.contains("contains") && !found[2].1.contains("contains_key"), "{}", found[2].1);
    assert!(found.iter().all(|(_, _, certainty)| *certainty == Certainty::High));
}

#[test]
fn a_lookup_on_a_type_the_project_declares_or_the_analyzer_cannot_settle_is_not_reported() {
    let source = "pub struct Value;\n\
        impl Value { pub fn get(&self, _key: &str) -> Option<u8> { None } }\n\
        pub fn f(value: &Value, other: json::Value) -> bool {\n\
        value.get(\"a\").is_some() || other.get(\"a\").is_some()\n\
        }\n";
    assert!(findings("unnecessary-get-then-check", source).is_empty());
}

#[test]
fn clamp_is_suggested_only_for_literal_bounds_in_order() {
    let source = "pub fn f(x: i32, lo: i32) -> i32 {\n\
        let a = x.max(0).min(10);\n\
        let b = x.min(0).max(10);\n\
        let c = x.max(lo).min(10);\n\
        a + b + c\n\
        }\n";
    let found = findings("manual-clamp", source);
    assert_eq!(found.iter().map(|(line, _, _)| *line).collect::<Vec<_>>(), [2]);
    assert_eq!(found[0].2, Certainty::High);
}
