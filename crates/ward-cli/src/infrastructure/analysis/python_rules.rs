//! The Python and Rust rule files of the 0.12.x modules and the engine that runs them.

use crate::application::analysis::RuleToolkit;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine,
};
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_openapi::application::{OpenApiLanguageFrontend, openapi_providers};
use ward_lang_python::application::checks::python_providers;
use ward_lang_rust::application::checks::RustCheckProvider;
use ward_lang_rust::domain::scopes::RustScopes;
use ward_lang_rust::domain::suppression::RustSuppression;
use ward_lang_rust::infrastructure::builtins::RustBuiltins;

use super::rule_catalog;
use super::rule_files_bundled::{OPENAPI_RULE_FILES, PYTHON_RULE_FILES, RUST_RULE_FILES};

/// The engine with the Python and Rust frontends and every Python and Rust rule. A rule whose check is not ported yet
/// stays in the catalog: choosing it ends in an execution error that names it, not in a silent pass.
pub fn python_toolkit() -> RuleToolkit {
    let files: Vec<(&str, &str)> = PYTHON_RULE_FILES.iter().chain(OPENAPI_RULE_FILES).chain(RUST_RULE_FILES).copied().collect();
    let (catalog, mut catalog_errors) = rule_catalog::load(&files);
    // The core checks come once, with the Python providers; the Rust module adds only its own.
    let rust: Vec<Box<dyn ward_analysis_engine::application::rule::CheckProvider>> = vec![Box::new(RustCheckProvider)];
    let providers = python_providers().into_iter().chain(openapi_providers()).chain(rust).collect();
    let registry = match CheckRegistry::new(providers) {
        Ok(registry) => registry,
        Err(error) => {
            catalog_errors.push(error.to_string());
            return toolkit(CheckRegistry::empty(), catalog, catalog_errors);
        }
    };
    toolkit(registry, catalog, catalog_errors)
}

fn toolkit(registry: CheckRegistry, catalog: Vec<RuleDefinition>, catalog_errors: Vec<String>) -> RuleToolkit {
    let frontend = Arc::new(PythonFrontend) as Arc<dyn LanguageFrontend>;
    RuleToolkit {
        engine: RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry))),
        frontends: vec![
            FrontendSupport::new(AnalysisLanguage::Python, frontend),
            FrontendSupport::new(AnalysisLanguage::OpenApi, Arc::new(OpenApiLanguageFrontend)),
            FrontendSupport::new(AnalysisLanguage::Rust, Arc::new(RustFrontend))
                .with_suppression(Arc::new(RustSuppression))
                .with_scopes(Arc::new(RustScopes::new(Arc::new(RustBuiltins)))),
        ],
        catalog,
        catalog_errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_file_is_read_without_error() {
        assert!(rule_catalog::load(PYTHON_RULE_FILES).1.is_empty());
        assert!(rule_catalog::load(RUST_RULE_FILES).1.is_empty());
    }
}
