//! Every implemented Java rule runs on its `violating` and `passing` fixtures (the files under
//! `testdata/rules/java/<rule>/`) and reports exactly the positions of
//! `expected.txt`. A rule whose check is not registered yet is counted as pending, not failed; the
//! summary names the families, so a check that lands moves its rules from pending to passing.
//! `WARD_FIXTURES_CHECK=a,b` limits the run to the rules of those checks.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use toml::Value;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FixtureTypeFacts, FrontendSupport, ModifierTables,
    RuleEngine, RuleFile, parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{
    OptionValue, RuleCapability, RuleDefinition, apply_options,
};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::domain::flow::JavaControlFlow;
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;
use ward_lang_jvm::application::JVM_RULE_FILES;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

fn rule_files() -> Vec<PathBuf> {
    JVM_RULE_FILES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| !name.contains("/kotlin/") && !name.starts_with("rules/modifiers/"))
        .map(|name| {
            repository()
                .join("crates/ward-lang-jvm/resources")
                .join(name)
        })
        .collect()
}

fn rules() -> Vec<RuleDefinition> {
    rule_files()
        .iter()
        .flat_map(|file| {
            let text = fs::read_to_string(file).expect("rule file");
            RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
        })
        .filter(|rule| rule.languages().contains(&AnalysisLanguage::Java))
        .collect()
}

fn check_of(rule: &RuleDefinition) -> String {
    // A one-line body (`measure=lines; ...`) belongs to the measure matcher, not to a check.
    let Ok(body) = rule.body().parse::<toml::Table>() else {
        return String::new();
    };
    body.get("check")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn fixtures_of(rule: &RuleDefinition) -> PathBuf {
    let name = rule.id().strip_prefix("ward:").expect("ward id");
    repository()
        .join("testdata/rules")
        .join(name)
}

struct JavaModifiers(ModifierTable);

impl ModifierTables for JavaModifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

fn engine(registry: CheckRegistry) -> (RuleEngine, Vec<FrontendSupport>) {
    let path = repository().join("crates/ward-lang-jvm/resources/rules/modifiers/java.toml");
    let text = fs::read_to_string(&path).expect("the modifier table");
    let table = parse_modifier_table("java.toml", &text).expect("modifier table");
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(JavaModifiers(table)));
    let engine = RuleEngine::new(Arc::new(matcher));
    let frontend = Arc::new(JavaFrontend) as Arc<dyn LanguageFrontend>;
    (
        engine,
        vec![
            FrontendSupport::new(AnalysisLanguage::Java, frontend)
                .with_flow(Arc::new(JavaControlFlow))
                .with_capabilities([
                    RuleCapability::Taint,
                    RuleCapability::Dataflow,
                    RuleCapability::Cfg,
                ]),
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
    table
        .iter()
        .map(|(k, v)| (k.clone(), option_value(v)))
        .collect()
}

/// The path the rule sees: the first line of `filename-<fixture>.txt` or else of `filename.txt`
/// beside the fixture, if any.
fn unit_name(file: &Path) -> String {
    let fixture = file
        .file_name()
        .expect("name")
        .to_string_lossy()
        .into_owned();
    let stem = fixture
        .rsplit_once('.')
        .map_or(fixture.as_str(), |(stem, _)| stem);
    let own = file.with_file_name(format!("filename-{stem}.txt"));
    let named = if own.is_file() {
        own
    } else {
        file.with_file_name("filename.txt")
    };
    fs::read_to_string(named).map_or(fixture, |text| text.trim().to_owned())
}

/// The frontend, with the facts a fixture gets: its `types.json` when it ships one, else the
/// native facts of the JDK that runs the test. `WARD_NATIVE_FACTS=1` uses the native facts even
/// beside a `types.json`, to compare the two.
fn supports_for(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    file: &Path,
    unit: &SourceUnit,
) -> Vec<FrontendSupport> {
    let types = file.with_file_name("types.json");
    let forced = std::env::var("WARD_NATIVE_FACTS").is_ok_and(|v| v == "1");
    let facts: Arc<dyn TypeFacts> = if types.is_file() && !forced {
        let json = fs::read_to_string(&types).expect("types.json");
        Arc::new(
            FixtureTypeFacts::parse(&json).unwrap_or_else(|e| panic!("{}: {e}", types.display())),
        )
    } else {
        native_facts(unit)
    };
    engine
        .1
        .iter()
        .map(|support| support.clone().with_type_facts(Arc::clone(&facts)))
        .collect()
}

fn native_facts(unit: &SourceUnit) -> Arc<dyn TypeFacts> {
    let tree = JavaFrontend.parse(unit).tree;
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let trees = BTreeMap::from([(unit.path().to_owned(), tree)]);
    Arc::new(JavaTypeFacts::new(library, Arc::new(KotlinFrontend)).of(trees, &BTreeMap::new()))
}

fn positions(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    file: &Path,
) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let name = unit_name(file);
    let units = [SourceUnit::new(&name, AnalysisLanguage::Java, &text).expect("unit")];
    let supports = supports_for(engine, file, &units[0]);
    let result = engine.0.run(&units, &supports, std::slice::from_ref(rule));
    if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
        return Err("not run".to_owned());
    }
    let project = engine.0.run_project(&units, &supports, std::slice::from_ref(rule));
    let duplicates = engine.0.run_duplicates(&units, &supports, std::slice::from_ref(rule));
    Ok(result
        .findings()
        .iter()
        .chain(project.iter())
        .chain(duplicates.iter())
        .filter(|f| f.rule_id() == rule.id())
        // a `low` finding of a rule that reads types is checked by the unknown-type contract, not here (#1030);
        // a rule that declares `certainty = "low"` itself reports it here
        .filter(|f| rule.capability() != RuleCapability::Types || f.certainty() == ward_analysis_api::domain::ir::Certainty::High)
        .map(|f| format!("{}:{}", f.line().unwrap_or(0), f.column().unwrap_or(0)))
        .collect())
}

fn cases(directory: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("violating-") && name.ends_with(".java"))
        .map(|name| name["violating-".len()..name.len() - 5].to_owned())
        .collect();
    found.sort();
    if directory.join("violating.java").is_file() {
        found.insert(0, String::new());
    }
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
    let suffix = if case.is_empty() {
        String::new()
    } else {
        format!("-{case}")
    };
    let configured = apply_options(rule, &options_of(directory, &suffix)).expect("options");
    let violating = directory.join(format!("violating{suffix}.java"));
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
    let passing = directory.join(format!("passing{suffix}.java"));
    if passing.is_file() {
        return match positions(engine, &configured, &passing) {
            Ok(found) if found.is_empty() => None,
            Ok(found) => Some(format!("passing{suffix}: {found:?}")),
            Err(reason) => Some(reason),
        };
    }
    None
}

#[test]
fn every_implemented_java_rule_matches_its_fixtures() {
    let registry = CheckRegistry::new(java_providers()).expect("registry");
    // The whole-run checks (unused-definition, cyclic-import) are registered by the shared provider,
    // but the Java slice runs and measures them with its own vocabulary later. duplicate-code runs
    // through `run_duplicates`, over the one fixture unit, as the 0.12.x fixture test did.
    let known: Vec<String> = registry
        .names()
        .iter()
        .filter(|name| {
            !matches!(
                **name,
                "unused-definition" | "cyclic-import"
            )
        })
        .map(|n| (*n).to_owned())
        .collect();
    let only: Vec<String> = std::env::var("WARD_FIXTURES_CHECK")
        .map(|v| v.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let engine = engine(registry);
    let mut tally: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut failures = Vec::new();
    let mut pending = 0;
    let mut pending_by: BTreeMap<String, usize> = BTreeMap::new();
    let mut other = 0;
    let mut awaiting = 0;
    for rule in rules() {
        let check = check_of(&rule);
        let directory = fixtures_of(&rule);
        if !directory.is_dir() || (!only.is_empty() && !only.contains(&check)) {
            continue;
        }
        if check.is_empty() {
            other += 1;
            continue;
        }
        if check != "forbidden-node" && !known.contains(&check) {
            pending += 1;
            if std::env::var("WARD_SHOW").is_ok_and(|w| w == check) {
                eprintln!("SHOW {}\n{}", rule.id(), rule.body());
            }
            *pending_by.entry(check).or_default() += 1;
            continue;
        }
        let entry = tally.entry(check).or_default();
        entry.1 += 1;
        match cases(&directory)
            .iter()
            .find_map(|c| run_case(&engine, &rule, &directory, c))
        {
            None => entry.0 += 1,
            Some(why) if why == "not run" && rule.capability() != RuleCapability::Syntax => {
                entry.1 -= 1;
                awaiting += 1;
            }
            Some(why) => failures.push(format!("{}: {why}", rule.id())),
        }
    }
    for (check, (passed, total)) in &tally {
        eprintln!("fixtures {check}: {passed}/{total}");
    }
    for (check, count) in &pending_by {
        eprintln!("pending {check}: {count}");
    }
    eprintln!(
        "fixtures pending (check not ported): {pending}; awaiting a view: {awaiting}; other matchers: {other}"
    );
    assert!(
        failures.is_empty(),
        "{} failing:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
