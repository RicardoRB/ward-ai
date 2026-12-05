//! Every implemented Kotlin rule runs on its fixtures through the shared run of `fixtures`.

mod fixtures;

use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::application::checks::kotlin_providers;
use ward_lang_jvm::domain::kotlin_scopes::KotlinScopes;

/// No builtin names: the scope checks of the Kotlin rules do not read them.
fn no_builtins(_environments: &BTreeSet<String>) -> BTreeSet<String> {
    BTreeSet::new()
}

#[test]
fn every_implemented_kotlin_rule_matches_its_fixtures() {
    fixtures::run(&fixtures::Language {
        language: AnalysisLanguage::Kotlin,
        extension: "kt",
        modifiers: "kotlin.toml",
        frontend: Arc::new(KotlinFrontend),
        files: |name| name.contains("/kotlin/"),
        providers: kotlin_providers,
        scopes: Some(Arc::new(KotlinScopes::new(Arc::new(no_builtins)))),
    });
}
