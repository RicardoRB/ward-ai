//! The array sort check on small pieces of source text, with the type facts it is given.
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews};
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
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
fn an_array_or_tuple_of_something_other_than_strings_needs_a_compare_function() {
    assert_eq!(found_for_type("number", 1), 1);
    assert_eq!(found_for_type("string | number", 1), 1);
    assert_eq!(found_for_type("Date", 1), 1);
    assert_eq!(found_for_type("number", 2), 1);
    assert_eq!(found_for_type("[string, number]", 0), 1);
    assert_eq!(found_for_type("ReadonlyArray<boolean> | undefined", 0), 1);
    assert_eq!(found_for_type("Uint8Array", 1), 0);
}

#[test]
fn strings_unknown_elements_and_receivers_that_are_no_arrays_are_not_reported() {
    assert_eq!(found_for_type("string", 1), 0);
    assert_eq!(found_for_type("'a' | 'b'", 1), 0);
    assert_eq!(found_for_type("string | undefined", 1), 0);
    assert_eq!(found_for_type("T", 1), 0);
    assert_eq!(found_for_type("unknown", 1), 0);
    assert_eq!(found_for_type("string", 0), 0);
    assert_eq!(found_for_type("number[] | string", 0), 0);
    assert_eq!(found_for_type("Queue", 0), 0);
}

#[test]
fn without_type_facts_the_file_decides() {
    let found = |text: &str| {
        let (unit, tree, views) = parsed(text);
        check().matches_viewed(&tree, &unit, &views).len()
    };
    assert_eq!(found("values.sort();"), 0);
    assert_eq!(found("const values = [2, 1];\nvalues.sort();"), 1);
    assert_eq!(found("const values = ['b', 'a'];\nvalues.sort();"), 0);
}

#[test]
fn the_check_asks_the_engine_for_the_type_of_each_expression() {
    let need = check().needs();
    assert!(need.node_kinds.contains("singleExpression"));
    assert!(need.facts.contains(&FactKind::Type));
}

#[test]
fn a_tagged_template_on_a_method_is_not_a_call_of_it() {
    let (unit, tree, views) = parsed("const values = [2, 1];\nvalues.slice`x`.sort();\nvalues.slice(1).sort();");
    let found = check().matches_typed_viewed(&tree, &unit, &UnitTypeFacts::default(), &views);
    let lines: Vec<usize> = found.iter().filter_map(|found| found.span).map(|span| span.start_line()).collect();
    assert_eq!(lines, vec![3]);
}
