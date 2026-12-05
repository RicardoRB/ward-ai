//! Shared by the unit tests that run a typed check over a rule fixture and its type facts.
use std::fs;
use std::path::PathBuf;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_frontend::infrastructure::java::JavaFrontend;

pub fn fixture(rule: &str, file: &str) -> Option<String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../ward-cli/src/test/resources/rules/java")
        .join(rule);
    fs::read_to_string(dir.join(file)).ok()
}

/// The `line:column` of each finding of `find` on the violating fixture of `rule`, given the
/// facts of its `types.json`, or none when `with_facts` is false.
pub fn found<F>(rule: &str, with_facts: bool, find: F) -> Vec<String>
where
    F: Fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span>,
{
    let source = fixture(rule, "violating.java").expect("violating fixture");
    let json = fixture(rule, "types.json").unwrap_or_else(|| "{}".to_owned());
    let facts = if with_facts {
        parse_type_facts(&json).expect("facts")
    } else {
        UnitTypeFacts::default()
    };
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    find(&tree, &facts)
        .iter()
        .map(|span| format!("{}:{}", span.start_line(), span.start_column()))
        .collect()
}

/// The lines of `expected.txt` of the fixture of `rule`.
pub fn expected(rule: &str) -> Vec<String> {
    fixture(rule, "expected.txt")
        .expect("expected.txt")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Asserts that `find` reports exactly the expected positions with facts and nothing without.
pub fn assert_typed<F>(rule: &str, find: F)
where
    F: Fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span>,
{
    let mut got = found(rule, true, &find);
    got.sort();
    let mut want = expected(rule);
    want.sort();
    assert_eq!(got, want, "{rule}");
    assert!(found(rule, false, &find).is_empty(), "{rule} without facts");
}
