//! Direct cases of the immutable-class, method-override and non-serializable checks.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::application::rule::parse_type_facts;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::classes::immutable_class::immutable;
use ward_lang_jvm::domain::checks::inheritance::method_override::{Criteria, finder};
use ward_lang_jvm::domain::checks::serialization::non_serializable::non_serializable_write;

fn parsed(text: &str) -> (SyntaxNode, SourceUnit) {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, text).expect("unit");
    (JavaFrontend.parse(&unit).tree, unit)
}

fn immutable_fields(annotations: &[&str], final_only: bool, source: &str) -> Vec<String> {
    let (tree, unit) = parsed(source);
    let names = annotations.iter().map(|a| (*a).to_owned()).collect();
    immutable(names, final_only)(&tree, &unit)
        .into_iter()
        .map(|hit| hit.value)
        .collect()
}

const IMPORT: &str = "import com.google.errorprone.annotations.Immutable;\n";

#[test]
fn a_non_final_field_of_an_immutable_class_is_reported() {
    let source = format!("{IMPORT}@Immutable class A {{ int a; final int b = 1; static int c; }}");
    assert_eq!(immutable_fields(&[], false, &source), ["a"]);
}

#[test]
fn a_final_array_or_known_mutable_type_is_reported_unless_final_only() {
    let source = format!(
        "{IMPORT}import java.util.List;\n@Immutable class A {{ final int[] a = null; final List<String> b = null; final StringBuilder c = null; final String d = \"\"; }}"
    );
    assert_eq!(immutable_fields(&[], false, &source), ["a", "b", "c"]);
    assert!(immutable_fields(&[], true, &source).is_empty());
}

#[test]
fn a_list_that_is_not_imported_from_java_util_is_not_assumed_mutable() {
    let source = format!("{IMPORT}@Immutable class A {{ final List<String> b = null; }}");
    assert!(immutable_fields(&[], false, &source).is_empty());
}

#[test]
fn a_class_without_the_annotation_is_left_alone() {
    assert!(immutable_fields(&[], false, "class A { int a; }").is_empty());
    let jcip = "@net.jcip.annotations.Immutable class A { int a; }";
    assert_eq!(
        immutable_fields(&["net.jcip.annotations.Immutable"], true, jcip),
        ["a"]
    );
}

/// The number of reports for `void onStart() <block>` overriding an annotated method.
fn override_hits(criteria: Criteria, block: &str) -> usize {
    let method = format!("void onStart() {block}");
    let source = format!("class T extends Base {{\n@Override {method}\n}}\n");
    let (tree, _) = parsed(&source);
    let (start, end) = (11, 10 + method.len());
    let facts = parse_type_facts(&format!(
        r#"{{"2:{start}-2:{end}": {{"overrides": [{{"declaring": {{"name": "Base"}}, "name": "onStart",
            "params": [], "returns": {{"name": "void", "primitive": true}},
            "annotations": ["x.CallSuper"]}}]}}}}"#
    ))
    .expect("facts");
    finder(criteria)(&tree, &facts).len()
}

fn criteria(super_call: bool) -> Criteria {
    Criteria {
        overridden_annotations: BTreeSet::from(["x.CallSuper".to_owned()]),
        required_annotations: BTreeSet::new(),
        require_super_call: super_call,
    }
}

#[test]
fn an_override_that_never_calls_super_is_reported() {
    assert_eq!(override_hits(criteria(true), "{}"), 1);
    assert_eq!(override_hits(criteria(true), "{ super.onStart(); }"), 0);
    assert_eq!(override_hits(criteria(false), "{}"), 0);
}

#[test]
fn an_override_without_a_required_annotation_is_reported() {
    let mut needed = criteria(false);
    needed.required_annotations = BTreeSet::from(["x.Inject".to_owned()]);
    assert_eq!(override_hits(needed, "{}"), 1);
}

#[test]
fn a_method_with_no_facts_is_never_reported() {
    let (tree, _) = parsed("class T { void onStart() {} }");
    let none = UnitTypeFacts::default();
    assert!(finder(criteria(true))(&tree, &none).is_empty());
}

#[test]
fn a_write_without_facts_is_not_reported() {
    let (tree, _) = parsed("class A { void f(java.io.ObjectOutputStream o, Plain p) throws Exception { o.writeObject(p); } }");
    assert!(non_serializable_write()(&tree, &UnitTypeFacts::default()).is_empty());
}
