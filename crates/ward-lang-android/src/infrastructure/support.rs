//! What a rule run over Android units knows besides the tree.
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::FrontendSupport;

/// The support of the Android frontend: its project checks also read Java and Kotlin sources, for
/// the `R.type.name` accesses.
#[must_use]
pub fn android_support(frontend: Arc<dyn LanguageFrontend>) -> FrontendSupport {
    FrontendSupport::new(AnalysisLanguage::Android, frontend)
        .with_project_languages([AnalysisLanguage::Java, AnalysisLanguage::Kotlin])
}
