//! A rule whose decision depends on a type reports nothing for a type it cannot resolve (#1030),
//! and never a `high` finding. Every C# rule with capability `Types` runs its first violating
//! fixture with no type facts and must report exactly the positions of `expected-unknown-type.txt`
//! in its fixture folder (`line:column:low`), or nothing when it has none. The rules of `SYNTACTIC`
//! decide on what the file says and read a type only to leave a place out, so with no facts they
//! report what `expected.txt` lists.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FixtureTypeFacts, FrontendSupport, ModifierTables, RuleEngine, RuleFile,
    parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition, RuleRunResult};
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_lang_csharp::application::CSHARP_RULE_FILES;
use ward_lang_csharp::application::checks::csharp_providers;
use ward_lang_csharp::infrastructure::support::csharp_support;

/// The `Types` rules whose verdict needs no type: the facts only exempt.
const SYNTACTIC: [&str; 4] = [
    "ward:csharp/array-property",
    "ward:csharp/case-conversion-before-comparison",
    "ward:csharp/identifier-underscore",
    "ward:csharp/unsealed-public-attribute",
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct CSharpModifiers(ModifierTable);

impl ModifierTables for CSharpModifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

/// The C# engine with no type facts at all.
fn engine() -> (RuleEngine, Vec<FrontendSupport>) {
    let path = repository().join("crates/ward-lang-csharp/resources/rules/modifiers/csharp.toml");
    let text = fs::read_to_string(path).expect("the modifier table");
    let table = parse_modifier_table("csharp.toml", &text).expect("modifier table");
    let registry = CheckRegistry::new(csharp_providers(std::sync::Arc::new(ward_lang_csharp::infrastructure::conditional::FrontendConditionalCode::default()))).expect("registry");
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(CSharpModifiers(table)));
    let frontend = Arc::new(CSharpFrontend) as Arc<dyn LanguageFrontend>;
    let empty: Arc<dyn TypeFacts> = Arc::new(FixtureTypeFacts::default());
    (RuleEngine::new(Arc::new(matcher)), vec![csharp_support(frontend).with_type_facts(empty)])
}

/// The first violating fixture that reports, or `unknown-type.cs` when the folder has one.
fn unknown_type_case(directory: &Path) -> PathBuf {
    let own = directory.join("unknown-type.cs");
    if own.is_file() {
        return own;
    }
    let mut names: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("violating") && Path::new(name).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("cs")))
        .collect();
    names.sort();
    let name = names
        .into_iter()
        .find(|name| {
            let suffix = name.strip_prefix("violating").and_then(|rest| rest.strip_suffix(".cs")).unwrap_or_default();
            fs::read_to_string(directory.join(format!("expected{suffix}.txt"))).is_ok_and(|text| !text.trim().is_empty())
        })
        .expect("a violating fixture that reports");
    directory.join(name)
}

fn reported(engine: &(RuleEngine, Vec<FrontendSupport>), rule: &RuleDefinition, directory: &Path) -> Vec<String> {
    let file = unknown_type_case(directory);
    let text = fs::read_to_string(file).expect("fixture");
    let unit = SourceUnit::new("violating.cs", AnalysisLanguage::CSharp, text).expect("unit");
    let result = engine.0.run(std::slice::from_ref(&unit), &engine.1, std::slice::from_ref(rule));
    assert!(result.execution_errors().is_empty() && result.not_run().is_empty(), "{} did not run", rule.id());
    sorted_keys(&result, rule.id())
}

/// The `line:column:certainty` of each finding of `rule_id`, sorted, each once.
fn sorted_keys(result: &RuleRunResult, rule_id: &str) -> Vec<String> {
    let mut keys: Vec<String> = result
        .findings()
        .iter()
        .filter(|finding| finding.rule_id() == rule_id)
        .map(|finding| format!("{}:{}:{}", finding.line().unwrap_or(0), finding.column().unwrap_or(0), finding.certainty().key()))
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

fn listed(directory: &Path, name: &str) -> Vec<String> {
    fs::read_to_string(directory.join(name)).unwrap_or_default().lines().filter(|line| !line.trim().is_empty()).map(str::to_owned).collect()
}

#[test]
fn a_csharp_types_rule_reports_nothing_but_listed_low_findings_when_the_type_is_unknown() {
    let rules: Vec<RuleDefinition> = CSHARP_RULE_FILES
        .iter()
        .filter(|(name, _)| !name.starts_with("rules/modifiers/"))
        .flat_map(|(name, text)| RuleFile::read(name, text).expect("valid rule file"))
        .filter(|rule| rule.covers(AnalysisLanguage::CSharp) && rule.capability() == RuleCapability::Types)
        .collect();
    let engine = engine();
    let mut failures = Vec::new();
    for rule in &rules {
        let directory = repository().join("testdata/rules").join(rule.id().strip_prefix("ward:").expect("ward id"));
        let found = reported(&engine, rule, &directory);
        let syntactic = SYNTACTIC.contains(&rule.id());
        let mut expected = listed(&directory, if syntactic { "expected.txt" } else { "expected-unknown-type.txt" });
        if syntactic {
            expected = expected.iter().map(|line| if line.ends_with(":low") { line.clone() } else { format!("{line}:high") }).collect();
            expected.sort();
        }
        if (!syntactic && expected.iter().any(|line| !line.ends_with(":low"))) || expected != found {
            failures.push(format!("{}: {found:?} != {expected:?}", rule.id()));
        }
    }
    assert!(failures.is_empty(), "{} of {}:\n{}", failures.len(), rules.len(), failures.join("\n"));
}
