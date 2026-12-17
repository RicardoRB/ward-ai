//! Every implemented Kotlin rule runs on its fixtures through the shared run of `fixtures`: with the
//! facts of each `types.json`, and again with the native Kotlin facts in their place.

mod fixtures;

use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::application::checks::kotlin_providers;
use ward_lang_jvm::domain::flow::KotlinControlFlow;
use ward_lang_jvm::domain::kotlin_scopes::KotlinScopes;
use ward_lang_jvm::domain::types::KotlinTypeFacts;
use ward_lang_jvm::infrastructure::builtins::KotlinBuiltins;
use ward_lang_jvm::infrastructure::types::JdkImage;

fn native(unit: &SourceUnit) -> Arc<dyn TypeFacts> {
    let tree = KotlinFrontend.parse(unit).tree;
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    Arc::new(KotlinTypeFacts::new(library, Arc::new(JavaFrontend)).of(BTreeMap::from([(unit.path().to_owned(), tree)]), &BTreeMap::new()))
}

fn kotlin() -> fixtures::Language {
    fixtures::Language {
        language: AnalysisLanguage::Kotlin,
        extension: "kt",
        modifiers: "kotlin.toml",
        frontend: Arc::new(KotlinFrontend),
        files: |name| name.contains("/kotlin/"),
        providers: kotlin_providers,
        scopes: Some(Arc::new(KotlinScopes::new(Arc::new(KotlinBuiltins)))),
        flow: Some(Arc::new(KotlinControlFlow)),
        native: Some(native),
    }
}

#[test]
fn every_implemented_kotlin_rule_matches_its_fixtures() {
    fixtures::run(&kotlin());
}

/// The rules whose fixtures 0.12.4's native Kotlin facts do not type either, so the facts of the
/// port, which match 0.12.4's node for node (`kotlin_types`), cannot pass them.
const LIMITED_AS_IN_0_12: [(&str, &str); 8] = [
    ("ward:kotlin/avoid-referential-equality", "only class bodies are typed; the operands are parameters of a top-level function"),
    ("ward:kotlin/has-platform-type", "only top-level classes are typed; the local class in a function is not"),
    ("ward:kotlin/ignored-return-value", "the receiver's class is not declared in the fixture"),
    ("ward:kotlin/implicit-default-locale", "top-level functions, reads through `this` and extension calls are not typed"),
    ("ward:kotlin/map-get-with-not-null-assertion-operator", "only class bodies are typed; the map is a parameter of a top-level function"),
    ("ward:kotlin/redundant-suspend-modifier", "calls of top-level functions, as `println` and `plain`, are not resolved"),
    ("ward:kotlin/unreachable-catch-block", "Kotlin's default imports are not read, so IOException does not resolve"),
    ("ward:kotlin/unsafe-cast", "a written Int is the primitive int, not the boxed Integer"),
];

#[test]
fn every_kotlin_rule_with_a_types_json_matches_its_fixtures_from_native_facts() {
    fixtures::run_native(&kotlin(), &LIMITED_AS_IN_0_12);
}

/// `Types` rules that decide on what the file says (a written annotation or a `!!`), not on a
/// resolved type: their findings stay `high` without type facts.
const SOURCE_DECIDED: [&str; 0] = [];

#[test]
fn a_kotlin_types_rule_reports_nothing_but_listed_low_findings_when_the_type_is_unknown() {
    fixtures::run_unknown_type(&kotlin(), &SOURCE_DECIDED);
}
