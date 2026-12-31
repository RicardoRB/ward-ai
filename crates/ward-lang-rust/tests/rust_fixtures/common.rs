//! What the Rust rule tests share: the bundled rule files and an engine with every view.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use crate::rule_fixtures_rules::{read_rules, rule_paths};
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::WorkLimit;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine,
};
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::infrastructure::support::rust_support;
use ward_lang_rust::application::RUST_RULE_FILES;
use ward_lang_rust::application::checks::rust_providers;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

pub fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

pub fn rule_files() -> Vec<PathBuf> {
    rule_paths(
        &repository().join("crates/ward-lang-rust/resources"),
        RUST_RULE_FILES.iter().map(|(name, _)| *name),
    )
}

pub fn rules() -> Vec<RuleDefinition> {
    read_rules(&rule_files())
}

/// The engine analyses one unit per core, so the threads that share it in a run of the fixtures do not wait for
/// each other.
pub fn engine(registry: CheckRegistry) -> (RuleEngine, Vec<FrontendSupport>) {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let limit = Arc::new(WorkLimit::new(cores).expect("a computer has a core"));
    let engine = RuleEngine::with_limit(Arc::new(DeclarativeRuleMatcher::new(registry)), limit);
    let support = rust_support(Arc::new(RustFrontend));
    (engine, vec![support])
}

/// What `read` makes of each finding that the bundled rule `rule` reports on the file `path` with the text `source`.
pub fn findings_of<T>(rule: &str, path: &str, source: &str, read: impl Fn(&AnalysisFinding) -> T) -> Vec<T> {
    let engine = engine(CheckRegistry::new(rust_providers()).expect("registry"));
    let units = vec![SourceUnit::new(path, AnalysisLanguage::Rust, source).expect("unit")];
    let frontends: Vec<_> = engine.1.iter().map(|support| support.for_units(&units, &Default::default(), &Arc::new(WorkLimit::serial()))).collect();
    let definition: Vec<_> = rules().into_iter().filter(|r| r.id() == format!("ward:rust/{rule}")).collect();
    assert_eq!(definition.len(), 1, "{rule} is a bundled rule");
    engine.0.run(&units, &frontends, &definition).findings().iter().map(read).collect()
}
