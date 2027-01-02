//! The unsafe type assertion check on an assertion that adds members to the type of its operand.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::checks::lint::{TypedFind, UnsafeTypeAssertionCheck};

/// The number of findings on `s as Stream & <members>;` where `s` is a `Stream`.
fn found(members: &str) -> usize {
    let text = format!("s as Stream & {members};");
    let unit = SourceUnit::new("a.ts", AnalysisLanguage::TypeScript, text).expect("a valid unit");
    let tree = TypeScriptFrontend.parse(&unit).tree;
    let facts = parse_type_facts(r#"{"1:1": {"type": {"name": "Stream", "args": [], "array": 0, "primitive": false}}}"#).expect("type facts");
    UnsafeTypeAssertionCheck::new("m".to_owned()).find(&tree, &facts).len()
}

#[test]
fn a_required_member_added_after_an_optional_object_member_narrows() {
    assert_eq!(found("{ a?: number; b: string }"), 1);
    assert_eq!(found("{ a?: { x: number }; b: string }"), 1);
}

#[test]
fn the_separators_inside_an_optional_member_do_not_start_another_member() {
    assert_eq!(found("{ a?: { x: number; y: number } }"), 0);
    assert_eq!(found("{ a?: Map<string, number>, b?: (x: number, y: number) => void }"), 0);
}
