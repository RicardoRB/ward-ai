//! Every implemented Kotlin rule runs on its fixtures through the shared run of `fixtures`.

mod fixtures;

use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::application::checks::kotlin_providers;
use ward_lang_jvm::domain::flow::KotlinControlFlow;
use ward_lang_jvm::domain::kotlin_scopes::KotlinScopes;
use ward_lang_jvm::infrastructure::builtins::KotlinBuiltins;

#[test]
fn every_implemented_kotlin_rule_matches_its_fixtures() {
    fixtures::run(&fixtures::Language {
        language: AnalysisLanguage::Kotlin,
        extension: "kt",
        modifiers: "kotlin.toml",
        frontend: Arc::new(KotlinFrontend),
        files: |name| name.contains("/kotlin/"),
        providers: kotlin_providers,
        scopes: Some(Arc::new(KotlinScopes::new(Arc::new(KotlinBuiltins)))),
        flow: Some(Arc::new(KotlinControlFlow)),
    });
}
