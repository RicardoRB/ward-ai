//! Every implemented Java rule runs on its fixtures through the shared run of `fixtures`.

mod fixtures;

use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::application::checks::java_providers;

#[test]
fn every_implemented_java_rule_matches_its_fixtures() {
    fixtures::run(&fixtures::Language {
        language: AnalysisLanguage::Java,
        extension: "java",
        modifiers: "java.toml",
        frontend: Arc::new(JavaFrontend),
        files: |name| !name.contains("/kotlin/") && !name.contains("modifiers"),
        providers: java_providers,
        scopes: None,
    });
}
