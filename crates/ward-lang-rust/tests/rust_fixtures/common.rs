//! What the Rust rule tests share: the bundled rule files and an engine with every view.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use toml::Value;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine, RuleFile,
};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::flow::RustControlFlow;
use ward_lang_rust::domain::scopes::RustScopes;
use ward_lang_rust::domain::suppression::RustSuppression;
use ward_lang_rust::infrastructure::builtins::RustBuiltins;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

pub fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

pub fn rule_files() -> Vec<PathBuf> {
    let list = repository()
        .join("ward-lang-rust/src/main/java/dev/ward/analysis/application/rust/RustRuleFiles.java");
    let text = fs::read_to_string(list).expect("the rule file list");
    text.lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|line| line.split('"').next())
        .map(|name| repository().join("ward-lang-rust/src/main/resources").join(name))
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
    let frontend = Arc::new(RustFrontend) as Arc<dyn LanguageFrontend>;
    let support = FrontendSupport::new(AnalysisLanguage::Rust, frontend)
        .with_suppression(Arc::new(RustSuppression))
        .with_scopes(Arc::new(RustScopes::new(Arc::new(RustBuiltins))))
        .with_flow(Arc::new(RustControlFlow))
        .with_capabilities([RuleCapability::Dataflow, RuleCapability::Taint]);
    (engine, vec![support])
}
