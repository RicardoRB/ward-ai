//! What the Python rule tests share: the bundled rule files and an engine with every view.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use toml::Value;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine, RuleFile,
};
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::application::checks::python_providers;
use ward_lang_python::domain::flow::PythonControlFlow;
use ward_lang_python::domain::scopes::PythonScopes;
use ward_lang_python::infrastructure::builtins::PythonBuiltins;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

pub fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

pub fn rule_files() -> Vec<PathBuf> {
    let list = repository().join(
        "ward-lang-python/src/main/java/dev/ward/analysis/application/python/PythonRuleFiles.java",
    );
    let text = fs::read_to_string(list).expect("the rule file list");
    text.lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|line| line.split('"').next())
        .map(|name| {
            repository()
                .join("ward-lang-python/src/main/resources")
                .join(name)
        })
        .collect()
}

pub fn rules() -> Vec<RuleDefinition> {
    rule_files()
        .iter()
        .flat_map(|file| {
            let text = fs::read_to_string(file).expect("rule file");
            RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
        })
        .collect()
}

pub fn check_of(rule: &RuleDefinition) -> String {
    // A one-line body (`measure=lines; ...`) belongs to the measure matcher, not to a check.
    let Ok(body) = rule.body().parse::<toml::Table>() else {
        return String::new();
    };
    body.get("check")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

pub fn engine(registry: CheckRegistry) -> (RuleEngine, Vec<FrontendSupport>) {
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
    let frontend = Arc::new(PythonFrontend) as Arc<dyn LanguageFrontend>;
    let support = FrontendSupport::new(AnalysisLanguage::Python, frontend)
        .with_scopes(Arc::new(PythonScopes::new(Arc::new(PythonBuiltins))))
        .with_flow(Arc::new(PythonControlFlow));
    (engine, vec![support])
}

/// The lines `ward:python/<rule>` reports on `source`.
pub fn lines(rule: &str, source: &str) -> Vec<usize> {
    let registry = CheckRegistry::new(python_providers()).expect("registry");
    let (runner, frontends) = engine(registry);
    let units = [SourceUnit::new("m.py", AnalysisLanguage::Python, source).expect("unit")];
    let chosen: Vec<_> = rules()
        .into_iter()
        .filter(|candidate| candidate.id() == format!("ward:python/{rule}"))
        .collect();
    assert_eq!(chosen.len(), 1, "one rule named {rule}");
    let result = runner.run(&units, &frontends, &chosen);
    assert!(result.execution_errors().is_empty());
    result
        .findings()
        .iter()
        .filter_map(|finding| finding.line())
        .collect()
}
