//! What the C# rule tests share: the repository paths, the bundled rule files, an engine and the options of a fixture.
use std::fs;
use crate::rule_fixtures_rules::{read_rules, rule_paths};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, ModifierTables, RuleEngine, parse_modifier_table};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_lang_csharp::application::checks::csharp_providers;
use ward_lang_csharp::infrastructure::support::csharp_support;
use ward_lang_csharp::application::CSHARP_RULE_FILES;

pub const ROOT: &str = env!("CARGO_MANIFEST_DIR");

pub fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

pub fn resources() -> PathBuf {
    repository().join("crates/ward-lang-csharp/resources")
}

pub fn rules() -> Vec<RuleDefinition> {
    let files = rule_paths(&resources(), CSHARP_RULE_FILES.iter().map(|(name, _)| *name));
    read_rules(&files)
        .into_iter()
        .filter(|rule| rule.languages().contains(&AnalysisLanguage::CSharp))
        .collect()
}

pub struct CSharpModifiers(ModifierTable);

impl ModifierTables for CSharpModifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

pub fn engine() -> (RuleEngine, Vec<FrontendSupport>) {
    let registry = CheckRegistry::new(csharp_providers(std::sync::Arc::new(ward_lang_csharp::infrastructure::conditional::FrontendConditionalCode::default()))).expect("registry");
    let path = resources().join("rules/modifiers/csharp.toml");
    let text = fs::read_to_string(path).expect("the modifier table");
    let table = parse_modifier_table("csharp.toml", &text).expect("modifier table");
    let matcher =
        DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(CSharpModifiers(table)));
    let frontend = Arc::new(CSharpFrontend) as Arc<dyn LanguageFrontend>;
    (
        RuleEngine::new(Arc::new(matcher)),
        vec![
            csharp_support(frontend),
        ],
    )
}
