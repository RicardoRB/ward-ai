//! The array sort check on small pieces of source text, with the type facts it is given.
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews};
use ward_frontend::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::checks::symbols::array_sort::ArraySortCompareCheck;
use ward_lang_node::domain::scopes::NodeScopes;

/// The unit, its tree and its scopes.
fn parsed(text: &str) -> (SourceUnit, SyntaxNode, UnitViews) {
    let unit = SourceUnit::new("a.ts", AnalysisLanguage::TypeScript, text).expect("a valid unit");
    let tree = TypeScriptFrontend.parse(&unit).tree;
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    let analysis: Arc<dyn ScopeAnalysis> = Arc::new(NodeScopes::new(none));
    let views = UnitViews { scopes: Some(ScopeView::new(analysis.analyze(&unit, &tree), analysis)), flow: None, ..UnitViews::default() };
    (unit, tree, views)
}

fn check() -> ArraySortCompareCheck {
    ArraySortCompareCheck("m".to_owned())
}

/// The findings on `values.sort();` when the type facts say that `values` has the type `name`
/// with `array` dimensions.
fn found_for_type(name: &str, array: usize) -> usize {
    let (unit, tree, views) = parsed("values.sort();");
    let facts = format!(r#"{{"1:1": {{"type": {{"name": "{name}", "args": [], "array": {array}, "primitive": false}}}}}}"#);
    let facts = parse_type_facts(&facts).expect("type facts");
    check().matches_typed_viewed(&tree, &unit, &facts, &views).len()
}

#[test]
fn a_receiver_whose_type_is_only_typed_arrays_sorts_by_number() {
    assert_eq!(found_for_type("Uint8Array<ArrayBufferLike>", 0), 0);
    assert_eq!(found_for_type("Int8Array | Float64Array", 0), 0);
}

#[test]
fn a_type_that_is_not_only_typed_arrays_still_needs_a_compare_function() {
    assert_eq!(found_for_type("Uint8Array | string", 0), 1);
    assert_eq!(found_for_type("Uint8Array", 1), 1);
    assert_eq!(found_for_type("string", 0), 1);
}

#[test]
fn without_type_facts_a_sort_without_a_compare_function_is_still_reported() {
    let (unit, tree, views) = parsed("values.sort();");
    assert_eq!(check().matches_viewed(&tree, &unit, &views).len(), 1);
}

#[test]
fn the_check_asks_the_engine_for_the_type_of_each_expression() {
    let need = check().needs();
    assert!(need.node_kinds.contains("singleExpression"));
    assert!(need.facts.contains(&FactKind::Type));
}

#[test]
fn a_tagged_template_on_a_typed_array_method_is_not_a_call_of_it() {
    let (unit, tree, views) = parsed("const bytes = new Uint8Array(2);\nbytes.subarray`x`.sort();\nbytes.subarray(1).sort();");
    let found = check().matches_typed_viewed(&tree, &unit, &UnitTypeFacts::default(), &views);
    let lines: Vec<usize> = found.iter().filter_map(|found| found.span).map(|span| span.start_line()).collect();
    assert_eq!(lines, vec![2]);
}
