//! What the Swift rule tests share: the shipped Swift rules and an engine over the Swift frontend,
//! its scopes and its control flow.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, ModifierTables, RuleEngine, RuleFile, parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_frontend::infrastructure::swift::SwiftFrontend;
use ward_lang_swift::domain::flow::SwiftControlFlow;
use ward_lang_swift::domain::scopes::SwiftScopes;
use ward_lang_swift::infrastructure::builtins::SwiftBuiltins;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

pub fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

fn rule_files() -> Vec<PathBuf> {
    let list = repository().join(
        "ward-lang-swift/src/main/java/dev/ward/analysis/application/swift/SwiftRuleFiles.java",
    );
    let text = fs::read_to_string(list).expect("the rule file list");
    text.lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|line| line.split('"').next())
        .map(|name| {
            repository()
                .join("ward-lang-swift/src/main/resources")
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
        .filter(|rule| rule.languages().contains(&AnalysisLanguage::Swift))
        .collect()
}

struct SwiftModifiers(ModifierTable);

impl ModifierTables for SwiftModifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

pub fn engine(registry: CheckRegistry) -> (RuleEngine, Vec<FrontendSupport>) {
    let path = repository().join("ward-lang-swift/src/main/resources/rules/modifiers/swift.toml");
    let text = fs::read_to_string(&path).expect("the modifier table");
    let table = parse_modifier_table("swift.toml", &text).expect("modifier table");
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(SwiftModifiers(table)));
    let engine = RuleEngine::new(Arc::new(matcher));
    let frontend = Arc::new(SwiftFrontend) as Arc<dyn LanguageFrontend>;
    (
        engine,
        vec![FrontendSupport::new(AnalysisLanguage::Swift, frontend)
            .with_scopes(Arc::new(SwiftScopes::new(Arc::new(SwiftBuiltins))))
            .with_flow(Arc::new(SwiftControlFlow))
            .with_capabilities([RuleCapability::Symbols, RuleCapability::Dataflow, RuleCapability::Taint])],
    )
}
