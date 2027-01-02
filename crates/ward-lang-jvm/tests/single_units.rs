//! Direct cases of the redundant-interface and unused-collection-modified checks.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::classes::redundant_interface::redundant_interface;
use ward_lang_jvm::domain::checks::unused::unused_collection::unused_collection_modified;

fn run(find: ward_lang_jvm::domain::checks::finder_checks::FindBoxed, source: &str) -> Vec<String> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    find(&tree, &unit)
        .into_iter()
        .map(|hit| hit.value)
        .collect()
}

#[test]
fn an_interface_already_provided_by_another_is_redundant() {
    let source = "interface A {} interface B extends A {} class C implements A, B {}";
    assert_eq!(run(redundant_interface(), source), ["A"]);
}

#[test]
fn an_interface_provided_by_the_superclass_is_redundant() {
    let source = "interface A {} class P implements A {} class C extends P implements A {}";
    assert_eq!(run(redundant_interface(), source), ["A"]);
}

#[test]
fn unrelated_interfaces_are_not_redundant() {
    let source = "interface A {} interface B {} class C implements A, B {}";
    assert!(run(redundant_interface(), source).is_empty());
}

#[test]
fn a_collection_only_modified_is_reported() {
    let source = "class A { void m() { List<String> l = new ArrayList<>(); l.add(\"x\"); } }";
    assert_eq!(run(unused_collection_modified(), source).len(), 1);
}

#[test]
fn a_collection_that_is_read_is_not_reported() {
    let source = "class A { int m() { List<String> l = new ArrayList<>(); l.add(\"x\"); return l.size(); } }";
    assert!(run(unused_collection_modified(), source).is_empty());
}

#[test]
fn a_collection_never_touched_is_not_reported() {
    let source = "class A { void m() { List<String> l = new ArrayList<>(); } }";
    assert!(run(unused_collection_modified(), source).is_empty());
}
