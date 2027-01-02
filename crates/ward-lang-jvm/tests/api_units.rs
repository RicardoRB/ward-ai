//! Direct cases of the protocol buffer, API usage, bean and privileged call checks.

#[path = "common/fixtures.rs"]
mod fixtures;
#[path = "common/check.rs"]
mod check;

use check::assert_check;
use fixtures::assert_typed;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::calls::api_usage::{
    InternalApiCheck, Mode, UnitTypedCheck, bundle_deserialization_cast, library_call,
    restricted_api, restricted_need,
};
use ward_lang_jvm::domain::checks::classes::bean_checks::{invalid_java_bean, privileged_parameter_call};
use ward_lang_jvm::domain::checks::libraries::proto_checks as proto;
use ward_lang_jvm::domain::checks::finder_checks::{TypedFind, TypedHitFind};

fn hit_spans(find: TypedHitFind) -> TypedFind {
    Box::new(move |root, types| find(root, types).into_iter().map(|h| h.span).collect())
}

#[test]
fn proto_misuse_is_reported() {
    assert_typed("impossible-null-comparison", hit_spans(proto::proto_null_comparison()));
    assert_typed("proto-truth-mixed-descriptors", proto::proto_truth_mixed_descriptors());
    assert_typed("wrong-oneof", hit_spans(proto::wrong_oneof()));
}

#[test]
fn restricted_and_internal_apis_are_reported() {
    let restricted = UnitTypedCheck::new("{value}".to_owned(), restricted_need(), restricted_api());
    assert_check("restricted-api", &restricted);
    assert_check("internal-api-usage", &InternalApiCheck::new("{value}".to_owned()));
}

#[test]
fn an_internal_import_is_reported_without_type_facts() {
    use ward_analysis_engine::domain::check::RuleCheck;
    let source = "import sun.misc.Unsafe;\nimport com.sun.net.httpserver.HttpServer;\nimport static jdk.internal.misc.VM.isBooted;\nclass A {}";
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let found = InternalApiCheck::new("{value}".to_owned()).matches(&tree, &unit);
    let names: Vec<&str> = found.iter().map(|m| m.message.as_str()).collect();
    assert_eq!(names, ["sun.misc.Unsafe", "jdk.internal.misc.VM.isBooted"]);
}

#[test]
fn library_misuse_and_bundle_casts_are_reported() {
    assert_typed("dmi-doh", library_call(Mode::NullCheckOfConstant));
    assert_typed("dmi-vacuous-call-to-easymock-method", library_call(Mode::EmptyMocks));
    assert_typed("bundle-deserialization-cast", hit_spans(bundle_deserialization_cast()));
    assert_eq!(Mode::named("empty-mocks"), Some(Mode::EmptyMocks));
    assert_eq!(Mode::named("other"), None);
}

#[test]
fn a_privileged_parameter_call_is_reported() {
    assert_typed(
        "usc-potential-security-check-based-on-untrusted-source",
        hit_spans(privileged_parameter_call()),
    );
}

#[test]
fn a_class_that_is_not_a_bean_is_reported_in_the_listed_packages_only() {
    let source = "package a.b;\nclass Customer {\n  private String name;\n  private int age;\n  Customer(int x) {}\n  public String getName() { return name; }\n  public void setName(String n) { name = n; }\n}";
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let listed = invalid_java_bean(["a".to_owned()].into());
    let values: Vec<String> = listed(&tree, &unit).into_iter().map(|h| h.value).collect();
    assert_eq!(values, ["Customer constructor", "age"]);
    assert!(invalid_java_bean(["c".to_owned()].into())(&tree, &unit).is_empty());
    assert!(invalid_java_bean(Default::default())(&tree, &unit).is_empty());
}
