//! What the Rust rule tests share: the bundled rule files and an engine with every view.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use crate::rule_fixtures_rules::{read_rules, rule_paths};
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine,
};
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::infrastructure::support::rust_support;
use ward_lang_rust::application::RUST_RULE_FILES;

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

pub fn engine(registry: CheckRegistry) -> (RuleEngine, Vec<FrontendSupport>) {
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
    let support = rust_support(Arc::new(RustFrontend));
    (engine, vec![support])
}
