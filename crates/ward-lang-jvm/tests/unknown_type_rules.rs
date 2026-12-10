//! A rule whose decision depends on a type reports nothing when the engine cannot resolve the type
//! (#698): the violating fixtures of every Java rule with capability `Types` that ships a
//! `types.json` report no finding when the facts are unknown. A rule that needs a receiver or
//! argument type must therefore be a `Types` rule, not a text pattern.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use toml::Value;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FixtureTypeFacts, FrontendSupport, ModifierTables, RuleEngine, RuleFile,
    parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{OptionValue, RuleCapability, RuleDefinition, apply_options};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::application::JVM_RULE_FILES;
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::domain::flow::JavaControlFlow;

/// `Types` rules whose decision does not rest on a resolved type: the null flow rules follow `null`
/// literals and annotations, and the others read a constructor or a package name written in the
/// source.
const SYNTACTIC: [&str; 20] = [
    "ward:java/avoid-instantiating-objects-in-loops",
    "ward:java/assign-field-nullable",
    "ward:java/internal-api-usage",
    "ward:java/method-no-init",
    "ward:java/pass-nullable",
    "ward:java/return-nullable",
    "ward:java/string-instantiation",
    "ward:java/np-always-null",
    "ward:java/np-always-null-exception",
    "ward:java/np-argument-might-be-null",
    "ward:java/np-closing-null",
    "ward:java/np-guaranteed-deref",
    "ward:java/np-guaranteed-deref-on-exception-path",
    "ward:java/np-nonnull-return-violation",
    "ward:java/np-null-on-some-path",
    "ward:java/np-null-on-some-path-exception",
    "ward:java/np-null-on-some-path-might-be-infeasible",
    "ward:java/np-store-into-nonnull-field",
    "ward:java/rcn-redundant-nullcheck-would-have-been-a-npe",
    "ward:java/tq-comparing-values-with-incompatible-type-qualifiers",
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct JavaModifiers(ModifierTable);

impl ModifierTables for JavaModifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

/// The Java engine with no type fact known.
fn engine() -> (RuleEngine, Vec<FrontendSupport>) {
    let path = repository().join("crates/ward-lang-jvm/resources/rules/modifiers/java.toml");
    let text = fs::read_to_string(path).expect("the modifier table");
    let table = parse_modifier_table("java.toml", &text).expect("modifier table");
    let registry = CheckRegistry::new(java_providers()).expect("registry");
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(JavaModifiers(table)));
    let frontend = Arc::new(JavaFrontend) as Arc<dyn LanguageFrontend>;
    let support = FrontendSupport::new(AnalysisLanguage::Java, frontend)
        .with_flow(Arc::new(JavaControlFlow))
        .with_capabilities([RuleCapability::Taint, RuleCapability::Dataflow, RuleCapability::Cfg])
        .with_type_facts(Arc::new(FixtureTypeFacts::default()));
    (RuleEngine::new(Arc::new(matcher)), vec![support])
}

fn option_value(value: &Value) -> OptionValue {
    match value {
        Value::Integer(n) => OptionValue::Integer(*n),
        Value::Float(f) => OptionValue::Float(*f),
        Value::Boolean(b) => OptionValue::Boolean(*b),
        Value::Array(items) => OptionValue::List(items.iter().map(option_value).collect()),
        other => OptionValue::Text(other.as_str().unwrap_or_default().to_owned()),
    }
}

fn options_of(directory: &Path, suffix: &str) -> Vec<(String, OptionValue)> {
    let Ok(text) = fs::read_to_string(directory.join(format!("options{suffix}.toml"))) else {
        return Vec::new();
    };
    let table: toml::Table = text.parse().expect("options");
    table.iter().map(|(key, value)| (key.clone(), option_value(value))).collect()
}

/// The suffixes of the violating fixtures: empty for `violating.java`, `-<case>` for the others.
fn cases(directory: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| Some(format!("-{}", name.strip_prefix("violating-")?.strip_suffix(".java")?)))
        .collect();
    found.sort();
    if directory.join("violating.java").is_file() {
        found.insert(0, String::new());
    }
    found
}

/// The path the rule sees, as the fixture test gives it.
fn unit_name(directory: &Path, suffix: &str) -> String {
    let fixture = format!("violating{suffix}.java");
    let own = directory.join(format!("filename-violating{suffix}.txt"));
    let named = if own.is_file() { own } else { directory.join("filename.txt") };
    fs::read_to_string(named).map_or(fixture, |text| text.trim().to_owned())
}

#[test]
fn a_java_types_rule_reports_nothing_when_the_type_is_unknown() {
    let rules: Vec<RuleDefinition> = JVM_RULE_FILES
        .iter()
        .filter(|(name, _)| !name.starts_with("rules/modifiers/"))
        .flat_map(|(name, text)| RuleFile::read(name, text).expect("valid rule file"))
        .filter(|rule| rule.covers(AnalysisLanguage::Java) && rule.capability() == RuleCapability::Types && !SYNTACTIC.contains(&rule.id()))
        .collect();
    let engine = engine();
    let mut checked = 0;
    let mut reported = Vec::new();
    for rule in &rules {
        let directory = repository().join("testdata/rules").join(rule.id().strip_prefix("ward:").expect("ward id"));
        if !directory.join("types.json").is_file() {
            continue;
        }
        for suffix in cases(&directory) {
            let file = directory.join(format!("violating{suffix}.java"));
            let text = fs::read_to_string(&file).expect("fixture");
            let configured = apply_options(rule, &options_of(&directory, &suffix)).expect("options");
            let unit = SourceUnit::new(unit_name(&directory, &suffix), AnalysisLanguage::Java, &text).expect("unit");
            let result = engine.0.run(std::slice::from_ref(&unit), &engine.1, std::slice::from_ref(&configured));
            checked += 1;
            if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
                reported.push(format!("{} violating{suffix}: not run", rule.id()));
            } else if !result.findings().is_empty() {
                reported.push(format!("{} violating{suffix}", rule.id()));
            }
        }
    }
    assert!(checked > 0);
    assert!(reported.is_empty(), "{} of {checked}:\n{}", reported.len(), reported.join("\n"));
}
