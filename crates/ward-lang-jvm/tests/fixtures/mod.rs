//! The fixture run shared by the JVM languages: every implemented rule runs on its `violating` and
//! `passing` fixtures (the files under `testdata/rules/<language>/<rule>/`) and
//! reports exactly the positions of `expected.txt`. A rule whose check is not registered yet is
//! counted as pending, not failed; the summary names the families, so a check that lands moves its
//! rules from pending to passing. `WARD_FIXTURES_CHECK=a,b` limits the run to the rules of those
//! checks.

use crate::rule_fixtures_rules::{read_rules, rule_paths};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend, ScopeAnalysis};
use ward_analysis_engine::application::rule::{
    CheckProvider, CheckRegistry, DeclarativeRuleMatcher, FrontendSupport,
    ModifierTables, RuleEngine, parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_lang_jvm::application::JVM_RULE_FILES;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

pub(crate) fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

/// What differs between the JVM languages a fixture run covers.
pub struct Language {
    pub language: AnalysisLanguage,
    /// The fixture extension, without the dot.
    pub extension: &'static str,
    /// The modifier table under `crates/ward-lang-jvm/resources/rules/modifiers/`.
    pub modifiers: &'static str,
    pub frontend: Arc<dyn LanguageFrontend>,
    /// Whether an entry of `JvmRuleFiles` holds rules of this language.
    pub files: fn(&str) -> bool,
    pub providers: fn() -> Vec<Box<dyn CheckProvider>>,
    /// The scope analysis of the language, if the rules read scopes.
    pub scopes: Option<Arc<dyn ScopeAnalysis>>,
    /// The control-flow lowering of the language, if the rules read graphs.
    pub flow: Option<Arc<dyn ControlFlowLowering>>,
    /// The capabilities the control-flow lowering gives the rules.
    pub capabilities: &'static [RuleCapability],
}

pub(crate) fn rules(language: &Language) -> Vec<RuleDefinition> {
    let files = rule_paths(
        &repository().join("crates/ward-lang-jvm/resources"),
        JVM_RULE_FILES.iter().map(|(name, _)| *name).filter(|name| (language.files)(name)),
    );
    read_rules(&files)
        .into_iter()
        .filter(|rule| rule.languages().contains(&language.language))
        .collect()
}

pub(crate) struct Engine {
    pub(crate) rules: RuleEngine,
    pub(crate) supports: Vec<FrontendSupport>,
    pub(crate) language: AnalysisLanguage,
    pub(crate) extension: &'static str,
}

struct Modifiers(ModifierTable);

impl ModifierTables for Modifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

pub(crate) fn engine(language: &Language, registry: CheckRegistry) -> Engine {
    let path = repository()
        .join("crates/ward-lang-jvm/resources/rules/modifiers")
        .join(language.modifiers);
    let text = fs::read_to_string(&path).expect("the modifier table");
    let table = parse_modifier_table(language.modifiers, &text).expect("modifier table");
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(Modifiers(table)));
    let mut support = FrontendSupport::new(language.language, language.frontend.clone());
    if let Some(scopes) = &language.scopes {
        support = support.with_scopes(scopes.clone());
    }
    if let Some(flow) = &language.flow {
        support = support
            .with_flow(flow.clone())
            .with_capabilities(language.capabilities.iter().copied());
    }
    Engine {
        rules: RuleEngine::new(Arc::new(matcher)),
        supports: vec![support],
        language: language.language,
        extension: language.extension,
    }
}
