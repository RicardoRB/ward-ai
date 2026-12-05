//! Every implemented C# rule runs on its `violating` and `passing` fixtures (the files under
//! `ward-cli/src/test/resources/rules/csharp/<rule>/`) and reports exactly the positions of
//! `expected.txt`, as `RuleCatalogFixturesTest` checks them on the Java side.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use toml::Value;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, ModifierTables, RuleEngine, RuleFile,
    parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{OptionValue, RuleDefinition, apply_options};
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_lang_csharp::application::checks::csharp_providers;
use ward_analysis_engine::domain::rule::RuleCapability;
use ward_lang_csharp::domain::flow::CSharpControlFlow;
use ward_lang_csharp::domain::scopes::CSharpScopes;
use ward_lang_csharp::domain::suppression::CSharpSuppression;
use ward_lang_csharp::infrastructure::builtins::CSharpBuiltins;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

fn resources() -> PathBuf {
    repository().join("ward-lang-csharp/src/main/resources")
}

fn rules() -> Vec<RuleDefinition> {
    let list = repository().join(
        "ward-lang-csharp/src/main/java/dev/ward/analysis/application/csharp/CSharpRuleFiles.java",
    );
    let text = fs::read_to_string(list).expect("the rule file list");
    text.lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|line| line.split('"').next())
        .filter(|name| !name.contains("modifiers"))
        .flat_map(|name| {
            let file = resources().join(name);
            let text = fs::read_to_string(&file).expect("rule file");
            RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
        })
        .filter(|rule| rule.languages().contains(&AnalysisLanguage::CSharp))
        .collect()
}

struct CSharpModifiers(ModifierTable);

impl ModifierTables for CSharpModifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

fn engine() -> (RuleEngine, Vec<FrontendSupport>) {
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
            FrontendSupport::new(AnalysisLanguage::CSharp, frontend)
                .with_suppression(Arc::new(CSharpSuppression))
                .with_scopes(Arc::new(CSharpScopes::new(Arc::new(CSharpBuiltins))))
                .with_flow(Arc::new(CSharpControlFlow))
                .with_capabilities([RuleCapability::Dataflow, RuleCapability::Taint]),
        ],
    )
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
    table.iter().map(|(k, v)| (k.clone(), option_value(v))).collect()
}

fn positions(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    file: &Path,
) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let name = file.file_name().expect("name").to_string_lossy().into_owned();
    let units = [SourceUnit::new(&name, AnalysisLanguage::CSharp, &text).expect("unit")];
    let rules = std::slice::from_ref(rule);
    let result = engine.0.run(&units, &engine.1, rules);
    if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
        return Err(format!(
            "not run: {:?} {:?}",
            result.execution_errors(),
            result.not_run()
        ));
    }
    let duplicates = engine.0.run_duplicates(&units, &engine.1, rules);
    Ok(result
        .findings()
        .iter()
        .chain(duplicates.iter())
        .filter(|f| f.rule_id() == rule.id())
        .map(|f| format!("{}:{}", f.line().unwrap_or(0), f.column().unwrap_or(0)))
        .collect())
}

fn cases(directory: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| Some(name.strip_prefix("violating-")?.strip_suffix(".cs")?.to_owned()))
        .collect();
    found.sort();
    found.insert(0, String::new());
    found
}

fn expected(directory: &Path, suffix: &str) -> Vec<String> {
    fs::read_to_string(directory.join(format!("expected{suffix}.txt")))
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// `None` when the case passes, else what differed.
fn run_case(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    directory: &Path,
    case: &str,
) -> Option<String> {
    let suffix = if case.is_empty() { String::new() } else { format!("-{case}") };
    let configured = apply_options(rule, &options_of(directory, &suffix)).expect("options");
    let violating = directory.join(format!("violating{suffix}.cs"));
    match positions(engine, &configured, &violating) {
        Err(reason) => return Some(reason),
        Ok(found) if found != expected(directory, &suffix) => {
            return Some(format!(
                "violating{suffix}: {found:?} != {:?}",
                expected(directory, &suffix)
            ));
        }
        Ok(_) => {}
    }
    let passing = directory.join(format!("passing{suffix}.cs"));
    if !passing.is_file() {
        return None;
    }
    match positions(engine, &configured, &passing) {
        Ok(found) if found.is_empty() => None,
        Ok(found) => Some(format!("passing{suffix}: {found:?}")),
        Err(reason) => Some(reason),
    }
}

#[test]
fn every_csharp_rule_matches_its_fixtures() {
    let engine = engine();
    let mut failures = Vec::new();
    let mut ran = 0;
    for rule in rules() {
        let name = rule.id().strip_prefix("ward:").expect("ward id");
        let directory = repository().join("ward-cli/src/test/resources/rules").join(name);
        assert!(directory.is_dir(), "{} has no fixtures", rule.id());
        ran += 1;
        if let Some(why) = cases(&directory)
            .iter()
            .find_map(|c| run_case(&engine, &rule, &directory, c))
        {
            failures.push(format!("{}: {why}", rule.id()));
        }
    }
    assert_eq!(ran, 37, "every C# rule has fixtures");
    assert!(failures.is_empty(), "{} failing:\n{}", failures.len(), failures.join("\n"));
}
