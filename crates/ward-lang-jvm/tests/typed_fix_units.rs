//! Typed checks whose fixtures gained passing cases: each must still report its violating fixture
//! and now spare the new passing cases, with the type facts of the fixture (#1079).

#[path = "common/fixtures.rs"]
mod fixtures;

use fixtures::{assert_typed, fixture};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::result_checks::vararg_primitive_array;

/// What `find` reports on the passing fixture of `rule` with its facts.
fn passing<F>(rule: &str, find: F) -> Vec<Span>
where
    F: Fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span>,
{
    let source = fixture(rule, "passing.java").expect("passing fixture");
    let json = fixture(rule, "types.json").unwrap_or_else(|| "{}".to_owned());
    let facts = parse_type_facts(&json).expect("facts");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &source).expect("unit");
    find(&JavaFrontend.parse(&unit).tree, &facts)
}

#[test]
fn primitive_array_is_reported_only_as_the_sole_vararg_of_a_spread_method() {
    let rule = "va-primitive-array-passed-to-object-vararg";
    assert_typed(rule, vararg_primitive_array());
    assert!(passing(rule, vararg_primitive_array()).is_empty());
}
