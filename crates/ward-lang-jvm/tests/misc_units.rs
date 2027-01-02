//! Direct cases of the format, log, pure-call, test-method and wildcard checks, run with the type
//! facts of their fixtures and inline.

#[path = "common/fixtures.rs"]
mod fixtures;

use ward_lang_jvm::domain::checks::calls::message_templates;
use ward_lang_jvm::domain::checks::calls::varargs_conditional;
use fixtures::{assert_typed, expected, fixture};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{RuleCheck, UnreferencedNameCheck};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::unused::anonymous_methods::uncallable_anonymous_method;
use ward_lang_jvm::domain::checks::calls::call_match::{CallContext, Criteria, Exempt, finder};
use ward_lang_jvm::domain::checks::inheritance::functional_interface::functional_interface_method_changed;
use ward_lang_jvm::domain::checks::test_code::junit_checks::unit_test_missing_annotation;

use ward_lang_jvm::domain::checks::calls::pure_calls::{ignored_pure_call, joda_to_self};
use ward_lang_jvm::domain::checks::finder_checks::{FindBoxed, TypedFind, TypedHitFind};
use ward_lang_jvm::domain::checks::concurrency::unlock_checks::unlock_without_lock;
use ward_lang_jvm::domain::checks::nullness::wildcard_checks::unsafe_wildcard;

fn hit_spans(find: TypedHitFind) -> TypedFind {
    Box::new(move |root, types| find(root, types).into_iter().map(|h| h.span).collect())
}

fn positions(find: &FindBoxed, source: &str) -> Vec<String> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    find(&tree, &unit)
        .iter()
        .map(|hit| format!("{}:{}", hit.span.start_line(), hit.span.start_column()))
        .collect()
}

/// The positions the shared `unreferenced-name` check reports on Java `source`.
fn unreferenced_positions(source: &str) -> Vec<String> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let check = UnreferencedNameCheck { message: "unused {value}".to_owned(), kotlin: false };
    let mut got: Vec<String> = check
        .matches(&tree, &unit)
        .iter()
        .filter_map(|hit| hit.span)
        .map(|span| format!("{}:{}", span.start_line(), span.start_column()))
        .collect();
    got.sort();
    got
}

fn assert_plain(rule: &str, find: &FindBoxed) {
    let source = fixture(rule, "violating.java").expect("violating fixture");
    let mut got = positions(find, &source);
    got.sort();
    let mut want = expected(rule);
    want.sort();
    assert_eq!(got, want, "{rule}");
}

/// What `find` reports on the passing fixture of `rule` with its facts.
fn passing<F>(rule: &str, find: F) -> Vec<Span>
where
    F: Fn(&ward_analysis_api::domain::ir::SyntaxNode, &UnitTypeFacts) -> Vec<Span>,
{
    let source = fixture(rule, "passing.java").expect("passing fixture");
    let facts = crate::fixtures::facts_of(rule, &source);
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &source).expect("unit");
    find(&JavaFrontend.parse(&unit).tree, &facts)
}

fn names(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn ignored_list_calls() -> TypedFind {
    finder(
        Criteria {
            declaring_types: names(&["java.util.List", "java.util.Set", "java.util.Map", "java.util.Collection"]),
            names: names(&["size", "isEmpty", "contains", "containsKey", "containsValue", "indexOf"]),
            receiver_types: BTreeSet::new(),
            receiver_array: false,
            text: JavaRegex::new("").expect("pattern").into(),
            spaced_text: JavaRegex::new("").expect("pattern").into(),
            ignored: true,
            argument_types: BTreeSet::new(),
            any_argument_types: BTreeSet::new(),
            argument_primitive_array: false,
            not_on_library_result: BTreeSet::new(),
            exempt: Exempt::Nothing,
        },
        CallContext::default(),
    )
}

#[test]
fn typed_checks_report_their_fixtures_and_spare_the_passing_ones() {
    assert_typed("lenient-format-string-validation", hit_spans(message_templates::lenient_format()));
    assert!(passing("lenient-format-string-validation", hit_spans(message_templates::lenient_format())).is_empty());
    assert_typed("inexact-varargs-conditional", varargs_conditional::varargs_conditional());
    assert!(passing("inexact-varargs-conditional", varargs_conditional::varargs_conditional()).is_empty());
    assert_typed("invalid-log-message-format", hit_spans(message_templates::invalid_log_message_format()));
    assert!(passing("invalid-log-message-format", hit_spans(message_templates::invalid_log_message_format())).is_empty());
    assert_typed("joda-to-self", joda_to_self());
    assert!(passing("joda-to-self", joda_to_self()).is_empty());
    assert_typed(
        "rv-return-value-ignored-no-side-effect",
        ignored_pure_call(ignored_list_calls()),
    );
    assert!(
        passing("rv-return-value-ignored-no-side-effect", ignored_pure_call(ignored_list_calls()))
            .is_empty()
    );
}

#[test]
fn anonymous_interface_and_lock_checks_report_their_fixtures() {
    assert_typed("umac-uncallable-method-of-anonymous-class", uncallable_anonymous_method());
    assert!(
        passing("umac-uncallable-method-of-anonymous-class", uncallable_anonymous_method())
            .is_empty()
    );
    assert_typed("functional-interface-method-changed", functional_interface_method_changed());
    assert!(
        passing("functional-interface-method-changed", functional_interface_method_changed())
            .is_empty()
    );
    let locks = names(&["java.util.concurrent.locks.Lock", "java.util.concurrent.locks.ReentrantLock"]);
    assert_typed(
        "cwo-closed-without-opened",
        hit_spans(unlock_without_lock(locks.clone())),
    );
    assert!(passing("cwo-closed-without-opened", hit_spans(unlock_without_lock(locks))).is_empty());
}

#[test]
fn imports_and_wildcards_report_their_fixtures() {
    let violating = fixture("unused-import", "violating.java").expect("violating fixture");
    let mut want = expected("unused-import");
    want.sort();
    assert_eq!(unreferenced_positions(&violating), want, "unused-import");
    assert_plain("unsafe-wildcard", &unsafe_wildcard());
    let spared = fixture("unsafe-wildcard", "passing.java").expect("passing fixture");
    assert!(positions(&unsafe_wildcard(), &spared).is_empty());
}

#[test]
fn an_import_is_used_by_a_doc_reference_but_not_after_a_dot() {
    let by_doc = "import a.B;\n/** See {@link B}. */\nclass C {}\n";
    assert!(unreferenced_positions(by_doc).is_empty());
    let after_dot = "import a.B;\nclass C { Object x = d.B; }\n";
    assert_eq!(unreferenced_positions(after_dot), ["1:1"]);
    let star = "import a.*;\nclass C {}\n";
    assert!(unreferenced_positions(star).is_empty());
    let annotation = "import a.Marker;\n@Marker class C {}\n";
    assert!(unreferenced_positions(annotation).is_empty());
}

#[test]
fn a_public_test_method_without_the_annotation_is_reported() {
    let pattern = || JavaRegex::new("Test").expect("pattern");
    let find = unit_test_missing_annotation(pattern(), false);
    let source = "class FooTest {\n  public void testA() {}\n  @Test public void testB() {}\n  void testC() {}\n  public void testD(int x) {}\n  public int testE() { return 1; }\n}\n";
    assert_eq!(positions(&find, source), ["2:10"]);
    let by_parent = "class Foo extends TestCase {\n  public void testA() {}\n}\n";
    assert!(positions(&find, by_parent).is_empty());
    let own_runner = format!("@RunWith(JUnit4.class)\n{by_parent}");
    assert_eq!(positions(&find, &own_runner), ["3:10"]);
    let other = "class Foo {\n  public void testA() {}\n}\n";
    assert!(positions(&find, other).is_empty());
}

#[test]
fn the_junit4_variant_needs_a_junit4_import() {
    let find = unit_test_missing_annotation(JavaRegex::new("Test").expect("pattern"), true);
    let body = "class FooTest {\n  public void testA() {}\n}\n";
    assert!(positions(&find, body).is_empty());
    let junit4 = format!("import org.junit.Assert;\n{body}");
    assert_eq!(positions(&find, &junit4), ["3:10"]);
    let jupiter = format!("import org.junit.jupiter.api.Test;\nimport org.junit.Assert;\n{body}");
    assert!(positions(&find, &jupiter).is_empty());
}
