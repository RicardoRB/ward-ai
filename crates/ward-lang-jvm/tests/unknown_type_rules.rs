//! A rule whose decision depends on a type reports nothing for a type it cannot resolve (#1030;
//! owner decision 2026-12-11: partial type facts stay silent) and never a `high` finding. Every
//! Java rule with capability `Types` runs its first violating fixture with no type facts and must
//! report exactly the positions of `expected-unknown-type.txt` in its fixture folder
//! (`line:column:low`, the deliberate low guesses of the rule itself), or nothing when it has none. The rules of `SYNTACTIC`
//! decide on what the source says, so their findings stay `high` and they have no such file.
//! `WARD_UNKNOWN_TYPE_WRITE=1` writes the files from what the rules report now.
mod fixtures;
#[path = "fixtures/unknown.rs"]
mod fixture_unknown;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures.rs"]
mod rule_fixtures;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_name.rs"]
mod rule_fixtures_name;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_rules.rs"]
mod rule_fixtures_rules;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_unknown.rs"]
mod rule_fixtures_unknown;

use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::rule::RuleCapability;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::domain::flow::JavaControlFlow;

/// `Types` rules whose decision does not rest on a resolved type: the null flow and nullness rules
/// follow `null` literals and the annotations written in the file, and the others read a
/// constructor or a package name written in the source.
const SYNTACTIC: [&str; 46] = [
    "ward:java/avoid-instantiating-objects-in-loops",
    "ward:java/assign-field-nullable",
    "ward:java/internal-api-usage",
    "ward:java/method-no-init",
    "ward:java/pass-nullable",
    "ward:java/return-nullable",
    "ward:java/return-missing-nullable",
    "ward:java/string-instantiation",
    "ward:java/np-always-null",
    "ward:java/np-always-null-exception",
    "ward:java/np-argument-might-be-null",
    "ward:java/np-closing-null",
    "ward:java/np-guaranteed-deref",
    "ward:java/np-guaranteed-deref-on-exception-path",
    "ward:java/np-nonnull-return-violation",
    "ward:java/np-null-on-some-path",
    "ward:java/np-null-on-some-path-exception",
    "ward:java/np-null-on-some-path-might-be-infeasible",
    "ward:java/np-store-into-nonnull-field",
    "ward:java/rcn-redundant-nullcheck-would-have-been-a-npe",
    "ward:java/tq-comparing-values-with-incompatible-type-qualifiers",
    "ward:java/unbox-nullable",
    "ward:java/dereference-nullable",
    "ward:java/assign-nullable-to-nonnull-array",
    "ward:java/cast-to-nonnull-arg-nonnull",
    "ward:java/switch-expression-nullable",
    "ward:java/field-no-init",
    "ward:java/nonnull-field-read-before-init",
    "ward:java/wrong-override-return",
    "ward:java/wrong-override-param",
    "ward:java/wrong-override-precondition",
    "ward:java/wrong-override-postcondition",
    "ward:java/annotation-value-invalid",
    "ward:java/postcondition-not-satisfied",
    "ward:java/precondition-not-satisfied",
    "ward:java/nullable-on-wrong-nested-class-level",
    "ward:java/nullable-varargs-unsupported",
    "ward:java/get-on-empty-optional",
    "ward:java/assign-generic-nullable",
    "ward:java/pass-nullable-generic",
    "ward:java/return-nullable-generic",
    "ward:java/wrong-override-return-generic",
    "ward:java/wrong-override-param-generic",
    "ward:java/type-parameter-cannot-be-nullable",
    "ward:java/generic-inference-failure",
    "ward:java/unrecognized-nullness-annotation-location",
];

#[test]
fn a_java_types_rule_reports_nothing_but_listed_low_findings_when_the_type_is_unknown() {
    let java = fixtures::Language {
        language: AnalysisLanguage::Java,
        extension: "java",
        modifiers: "java.toml",
        frontend: Arc::new(JavaFrontend) as Arc<dyn LanguageFrontend>,
        files: |name| !name.contains("/kotlin/") && !name.starts_with("rules/modifiers/"),
        providers: java_providers,
        scopes: None,
        flow: Some(Arc::new(JavaControlFlow)),
        capabilities: &[RuleCapability::Taint, RuleCapability::Dataflow, RuleCapability::Cfg],
    };
    fixture_unknown::run_unknown_type_of(&java, &SYNTACTIC);
}
