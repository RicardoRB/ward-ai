//! What the C# rule tests share: the repository paths, the bundled rule files, an engine and the options of a fixture.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use toml::Value;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, ModifierTables, RuleEngine, RuleFile, parse_modifier_table};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{OptionValue, RuleDefinition};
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
    CSHARP_RULE_FILES
        .iter()
        .map(|(name, _)| *name)
        .flat_map(|name| {
            let file = resources().join(name);
            let text = fs::read_to_string(&file).expect("rule file");
            RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
        })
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
    let registry = CheckRegistry::new(csharp_providers()).expect("registry");
    let path = resources().join("rules/modifiers/csharp.toml");
    let text = fs::read_to_string(&path).expect("the modifier table");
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

pub fn option_value(value: &Value) -> OptionValue {
    match value {
        Value::Integer(n) => OptionValue::Integer(*n),
        Value::Float(f) => OptionValue::Float(*f),
        Value::Boolean(b) => OptionValue::Boolean(*b),
        Value::Array(items) => OptionValue::List(items.iter().map(option_value).collect()),
        other => OptionValue::Text(other.as_str().unwrap_or_default().to_owned()),
    }
}

pub fn options_of(directory: &Path, suffix: &str) -> Vec<(String, OptionValue)> {
    let Ok(text) = fs::read_to_string(directory.join(format!("options{suffix}.toml"))) else {
        return Vec::new();
    };
    let table: toml::Table = text.parse().expect("options");
    table.iter().map(|(k, v)| (k.clone(), option_value(v))).collect()
}
