//! What the JVM providers register, and that a typed hit check reports a finding (#1047).

#[path = "common/fixtures.rs"]
mod fixtures;

use std::collections::BTreeSet;
use std::fs;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{CheckProvider, CheckRegistry};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::application::checks::taint::java_spec_source;
use ward_lang_jvm::application::checks::{JvmCheckProvider, java_providers, kotlin_providers};
use ward_lang_jvm::domain::checks::resources::close_resource::{self, Resources};
use ward_lang_jvm::domain::checks::finder_checks::TypedHitCheck;

fn fixture(rule: &str, file: &str) -> Option<String> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/rules/java");
    fs::read_to_string(format!("{dir}/{rule}/{file}")).ok()
}

#[test]
fn a_typed_hit_check_reports_its_message_with_the_value_at_the_place() {
    let rule = "close-resource";
    let source = fixture(rule, "violating.java").expect("violating fixture");
    let facts = fixtures::facts_of(rule, &source);
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let resources = Resources {
        types: BTreeSet::from(["java.lang.AutoCloseable".to_owned()]),
        ignored: BTreeSet::new(),
        created_here: false,
        exception_path: false,
    };
    let check = TypedHitCheck::new(
        "leak of {value}".to_owned(),
        close_resource::need(),
        close_resource::close_resource(resources),
    );
    let found = check.matches_typed(&tree, &unit, &facts);
    let names: Vec<&str> = found.iter().map(|hit| hit.message.as_str()).collect();
    assert_eq!(names[..4], ["leak of in", "leak of stream", "leak of stream", "leak of stream"]);
    assert_eq!(found[0].span.map(|span| span.start_line()), Some(5));
    assert_eq!(check.needs(), close_resource::need());
    fixtures::assert_typed(rule, |tree, facts| {
        check.matches_typed(tree, &unit, facts).iter().filter_map(|hit| hit.span).collect()
    });
    assert!(check.matches(&tree, &unit).is_empty());
    assert!(check.node_kinds().is_empty());
}

#[test]
fn the_jvm_provider_is_named_and_every_family_registers_checks() {
    assert_eq!(JvmCheckProvider.name(), "jvm");
    let registry = CheckRegistry::new(kotlin_providers()).expect("registry");
    for name in [
        "exposed-state",
        "lenient-format",
        "modifier-order",
        "redundant-interface",
        "kotlin-hidden-field",
        "kotlin-may-be-const",
        "proto-null-comparison",
        "kotlin-redundant-suspend",
        "kotlin-unused-parameter",
        "array-receiver-call",
        "need-braces",
    ] {
        assert!(registry.find(name).is_some(), "{name}");
    }
    let java = CheckRegistry::new(java_providers()).expect("registry");
    assert!(java.find("exposed-state").is_some());
}

#[test]
fn every_taint_specification_of_the_java_rules_resolves() {
    let source = java_spec_source();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-jvm/resources/taint/java");
    let mut checked = 0;
    for entry in fs::read_dir(dir).expect("taint directory") {
        let name = entry.expect("entry").file_name();
        let name = name.to_string_lossy().into_owned();
        if name.starts_with("ward-") {
            let path = format!("taint/java/{name}");
            assert!(source(&path).is_some(), "{path}");
            checked += 1;
        }
    }
    assert!(checked > 10);
    assert!(source("taint/java/missing.toml").is_none());
}
