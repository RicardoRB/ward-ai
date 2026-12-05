//! The Python rule files of the 0.12.x modules and the engine that runs them.

use crate::application::analysis::RuleToolkit;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine,
};
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::application::checks::python_providers;

use super::rule_catalog;
use super::rule_files_bundled::PYTHON_RULE_FILES;

/// The engine with the Python frontend and every Python rule. A rule whose check is not ported yet
/// stays in the catalog: choosing it ends in an execution error that names it, not in a silent pass.
pub fn python_toolkit() -> RuleToolkit {
    let (catalog, mut catalog_errors) = rule_catalog::load(PYTHON_RULE_FILES);
    let registry = match CheckRegistry::new(python_providers()) {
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
        frontends: vec![FrontendSupport::new(AnalysisLanguage::Python, frontend)],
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
    }
}
