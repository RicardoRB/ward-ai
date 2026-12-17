//! What the Python rule tests share: the bundled rule files and an engine with every view.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use toml::Value;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{DependencySupport, LanguageFrontend, ProjectContext, WorkLimit};
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine, RuleFile,
};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::application::checks::python_providers;
use ward_lang_python::domain::dependency::{PythonDependencyResolver, PythonProjectLayout};
use ward_lang_python::domain::flow::PythonControlFlow;
use ward_lang_python::domain::scopes::PythonScopes;
use ward_lang_python::domain::summary::PythonFileSummarizer;
use ward_lang_python::infrastructure::builtins::PythonBuiltins;
use ward_lang_python::application::PYTHON_RULE_FILES;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

pub fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

pub fn rule_files() -> Vec<PathBuf> {
    PYTHON_RULE_FILES
        .iter()
        .map(|(name, _)| *name)
        .map(|name| {
            repository()
                .join("crates/ward-lang-python/resources")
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
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)))
        .with_dependencies(dependencies());
    let frontend = Arc::new(PythonFrontend) as Arc<dyn LanguageFrontend>;
    let support = FrontendSupport::new(AnalysisLanguage::Python, frontend)
        .with_scopes(Arc::new(PythonScopes::new(Arc::new(PythonBuiltins))))
        .with_flow(Arc::new(PythonControlFlow::default()))
        .with_capabilities([RuleCapability::Symbols, RuleCapability::Taint]);
    (engine, vec![support])
}

/// The dependency analysis of Python files, with the project folder as the one source root.
pub fn dependencies() -> Vec<DependencySupport> {
    vec![DependencySupport {
        language: AnalysisLanguage::Python,
        summarizer: Arc::new(PythonFileSummarizer),
        resolver: Arc::new(PythonDependencyResolver::new(PythonProjectLayout::new(
            vec![String::new()],
        ))),
    }]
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

/// The `path:line` places `ward:python/<rule>` reports over the Python `sources` (path, text) with
/// the other project `files`, through the whole-run symbols pass.
pub fn symbol_places(rule: &str, sources: &[(&str, &str)], files: &[(&str, &str)]) -> Vec<String> {
    symbol_certainties(rule, sources, files).into_iter().map(|(place, _)| place).collect()
}

/// The `path:line` places and the certainty of what `symbol_places` reports.
pub fn symbol_certainties(
    rule: &str,
    sources: &[(&str, &str)],
    files: &[(&str, &str)],
) -> Vec<(String, ward_analysis_api::domain::ir::Certainty)> {
    let registry = CheckRegistry::new(python_providers()).expect("registry");
    let (runner, frontends) = engine(registry);
    let units: Vec<SourceUnit> = sources
        .iter()
        .map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Python, *text).expect("unit"))
        .collect();
    let chosen: Vec<_> = rules()
        .into_iter()
        .filter(|candidate| candidate.id() == format!("ward:python/{rule}"))
        .collect();
    let others = files
        .iter()
        .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
        .collect();
    runner
        .run_symbols(&units, &frontends, &dependencies(), &chosen, &others)
        .iter()
        .map(|f| (format!("{}:{}", f.file().unwrap_or_default(), f.line().unwrap_or(0)), f.certainty()))
        .collect()
}

/// The `path:line` places `ward:python/<rule>` reports over the Python `sources` (path, text) read
/// together, so a call can follow into another file, with the scopes of the project.
pub fn project_lines(rule: &str, sources: &[(&str, &str)]) -> Vec<String> {
    let registry = CheckRegistry::new(python_providers()).expect("registry");
    let (runner, frontends) = engine(registry);
    let units: Vec<SourceUnit> = sources
        .iter()
        .map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Python, *text).expect("unit"))
        .collect();
    let project = ProjectContext {
        units: units.clone(),
        files: std::collections::BTreeMap::new(),
        frontend: Arc::new(PythonFrontend),
        limit: Arc::new(WorkLimit::serial()),
    };
    let frontends: Vec<FrontendSupport> =
        frontends.iter().map(|support| support.for_project(&project)).collect();
    let chosen: Vec<_> = rules()
        .into_iter()
        .filter(|candidate| candidate.id() == format!("ward:python/{rule}"))
        .collect();
    let result = runner.run(&units, &frontends, &chosen);
    assert!(result.execution_errors().is_empty());
    let whole_project = runner.run_project(&units, &frontends, &chosen);
    result
        .findings()
        .iter()
        .chain(whole_project.iter())
        .map(|f| format!("{}:{}", f.file().unwrap_or_default(), f.line().unwrap_or(0)))
        .collect()
}
