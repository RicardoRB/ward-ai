//! The Python rule files of the 0.12.x modules and the engine that runs them.

use crate::application::analysis::RuleToolkit;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine, RuleFile, require_unique,
};
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::application::checks::python_providers;

/// The Python rule files: resource name and text. `PythonRuleFiles.java` lists the same files in the
/// same order; `the_list_is_the_one_of_the_java_module` fails when the two differ.
const PYTHON_RULE_FILES: &[(&str, &str)] = &[
    ("rules/duplication-python.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/duplication-python.toml")),
    ("rules/python-cycles.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python-cycles.toml")),
    ("rules/python-structural.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python-structural.toml")),
    ("rules/python-unused.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python-unused.toml")),
    ("rules/python/bugbear.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/bugbear.toml")),
    ("rules/python/checkstyle.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/checkstyle.toml")),
    ("rules/python/dead-code.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/dead-code.toml")),
    ("rules/python/flake8-2020.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/flake8-2020.toml")),
    ("rules/python/flake8-bandit-blocks.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/flake8-bandit-blocks.toml")),
    ("rules/python/flake8-bandit.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/flake8-bandit.toml")),
    ("rules/python/flake8-comprehensions.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/flake8-comprehensions.toml")),
    ("rules/python/flake8-debugger.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/flake8-debugger.toml")),
    ("rules/python/flake8-errmsg.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/flake8-errmsg.toml")),
    ("rules/python/flake8-implicit-str-concat.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/flake8-implicit-str-concat.toml")),
    ("rules/python/flake8-self.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/flake8-self.toml")),
    ("rules/python/flake8-simplify.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/flake8-simplify.toml")),
    ("rules/python/flake8-slots.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/flake8-slots.toml")),
    ("rules/python/pycodestyle.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/pycodestyle.toml")),
    ("rules/python/pyflakes.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/pyflakes.toml")),
    ("rules/python/pygrep-hooks.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/pygrep-hooks.toml")),
    ("rules/python/pylint-checks-a.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/pylint-checks-a.toml")),
    ("rules/python/pylint-checks-a2.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/pylint-checks-a2.toml")),
    ("rules/python/pylint-checks-b.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/pylint-checks-b.toml")),
    ("rules/python/pylint-checks-c.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/pylint-checks-c.toml")),
    ("rules/python/pylint-checks-d.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/pylint-checks-d.toml")),
    ("rules/python/pylint-flow.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/pylint-flow.toml")),
    ("rules/python/pylint.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/pylint.toml")),
    ("rules/python/python-style.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/python-style.toml")),
    ("rules/python/refurb-calls.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/refurb-calls.toml")),
    ("rules/python/refurb.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/refurb.toml")),
    ("rules/python/ruff-pylint.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/ruff-pylint.toml")),
    ("rules/python/security-taint.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/security-taint.toml")),
    ("rules/python/security.toml", include_str!("../../../../../ward-lang-python/src/main/resources/rules/python/security.toml")),
];

/// The engine with the Python frontend and every Python rule. A rule whose check is not ported yet
/// stays in the catalog: choosing it ends in an execution error that names it, not in a silent pass.
pub fn python_toolkit() -> RuleToolkit {
    let (catalog, mut catalog_errors) = catalog(PYTHON_RULE_FILES);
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

/// Every rule of `files` in file order, and a message for each file that cannot be used.
fn catalog(files: &[(&str, &str)]) -> (Vec<RuleDefinition>, Vec<String>) {
    let mut rules: Vec<RuleDefinition> = Vec::new();
    let mut errors = Vec::new();
    for (name, text) in files {
        match RuleFile::read(name, text).and_then(|file| require_unique(&rules, &file).map(|()| file)) {
            Ok(file) => rules.extend(file),
            Err(error) => errors.push(error.to_string()),
        }
    }
    (rules, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_the_one_of_the_java_module() {
        let java = std::fs::read_to_string("../../ward-lang-python/src/main/java/dev/ward/analysis/application/python/PythonRuleFiles.java").expect("list");
        let listed: Vec<&str> = java.lines().filter_map(|line| line.trim().strip_prefix('"')).filter_map(|line| line.split('"').next()).filter(|name| name.ends_with(".toml")).collect();
        let embedded: Vec<&str> = PYTHON_RULE_FILES.iter().map(|(name, _)| *name).collect();
        assert_eq!(embedded, listed);
    }

    #[test]
    fn every_rule_file_is_read_without_error() {
        assert!(catalog(PYTHON_RULE_FILES).1.is_empty());
    }
}
