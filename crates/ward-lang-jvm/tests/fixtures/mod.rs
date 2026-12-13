//! The fixture run shared by the JVM languages: every implemented rule runs on its `violating` and
//! `passing` fixtures (the files under `testdata/rules/<language>/<rule>/`) and
//! reports exactly the positions of `expected.txt`. A rule whose check is not registered yet is
//! counted as pending, not failed; the summary names the families, so a check that lands moves its
//! rules from pending to passing. `WARD_FIXTURES_CHECK=a,b` limits the run to the rules of those
//! checks.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use toml::Value;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend, ScopeAnalysis, TypeFacts};
use ward_analysis_engine::application::rule::{
    CheckProvider, CheckRegistry, DeclarativeRuleMatcher, FixtureTypeFacts, FrontendSupport,
    ModifierTables, RuleEngine, RuleFile, parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{
    OptionValue, RuleCapability, RuleDefinition, apply_options,
};
use ward_lang_jvm::application::JVM_RULE_FILES;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

/// Gives the native type facts of one unit.
pub type NativeFacts = fn(&SourceUnit) -> Arc<dyn TypeFacts>;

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
    /// The native type facts of a unit alone, for the run that replaces each `types.json` by them.
    pub native: Option<NativeFacts>,
}

fn rule_files(language: &Language) -> Vec<PathBuf> {
    JVM_RULE_FILES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| (language.files)(name))
        .map(|name| {
            repository()
                .join("crates/ward-lang-jvm/resources")
                .join(name)
        })
        .collect()
}

fn rules(language: &Language) -> Vec<RuleDefinition> {
    rule_files(language)
        .iter()
        .flat_map(|file| {
            let text = fs::read_to_string(file).expect("rule file");
            RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
        })
        .filter(|rule| rule.languages().contains(&language.language))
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

struct Engine {
    rules: RuleEngine,
    supports: Vec<FrontendSupport>,
    language: AnalysisLanguage,
    extension: &'static str,
    /// The native facts that replace each `types.json`, in the native run.
    native: Option<NativeFacts>,
}

struct Modifiers(ModifierTable);

impl ModifierTables for Modifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

fn engine(language: &Language, registry: CheckRegistry) -> Engine {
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
            .with_capabilities([RuleCapability::Dataflow, RuleCapability::Taint]);
    }
    Engine {
        rules: RuleEngine::new(Arc::new(matcher)),
        supports: vec![support],
        language: language.language,
        extension: language.extension,
        native: None,
    }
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

/// The frontend, with the facts of the `types.json` beside the fixture when there is one, or the
/// native facts of the unit in their place in the native run.
fn supports_for(engine: &Engine, file: &Path, unit: &SourceUnit) -> Vec<FrontendSupport> {
    let types = file.with_file_name("types.json");
    if !types.is_file() {
        return engine.supports.clone();
    }
    let facts: Arc<dyn TypeFacts> = match engine.native {
        Some(native) => native(unit),
        None => {
            let json = fs::read_to_string(&types).expect("types.json");
            Arc::new(FixtureTypeFacts::parse(&json).unwrap_or_else(|e| panic!("{}: {e}", types.display())))
        }
    };
    engine
        .supports
        .iter()
        .map(|support| support.clone().with_type_facts(Arc::clone(&facts)))
        .collect()
}

fn positions(engine: &Engine, rule: &RuleDefinition, file: &Path) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let name = unit_name(file);
    let unit = SourceUnit::new(&name, engine.language, &text).expect("unit");
    let supports = supports_for(engine, file, &unit);
    let result = engine
        .rules
        .run(&[unit], &supports, std::slice::from_ref(rule));
    if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
        return Err("not run".to_owned());
    }
    Ok(result
        .findings()
        .iter()
        .filter(|f| f.rule_id() == rule.id())
        // a `low` finding is checked by the unknown-type contract, not here (#1030)
        .filter(|f| f.certainty() == ward_analysis_api::domain::ir::Certainty::High)
        .map(|f| format!("{}:{}", f.line().unwrap_or(0), f.column().unwrap_or(0)))
        .collect())
}

fn cases(directory: &Path, extension: &str) -> Vec<String> {
    let dotted = format!(".{extension}");
    let mut found: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("violating-") && name.ends_with(&dotted))
        .map(|name| name["violating-".len()..name.len() - dotted.len()].to_owned())
        .collect();
    found.sort();
    if directory.join(format!("violating{dotted}")).is_file() {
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
    engine: &Engine,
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
    let violating = directory.join(format!("violating{suffix}.{}", engine.extension));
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
    let passing = directory.join(format!("passing{suffix}.{}", engine.extension));
    if passing.is_file() {
        return match positions(engine, &configured, &passing) {
            Ok(found) if found.is_empty() => None,
            Ok(found) => Some(format!("passing{suffix}: {found:?}")),
            Err(reason) => Some(reason),
        };
    }
    None
}

/// Runs every implemented rule of `language` on its fixtures and fails on any rule that differs.
pub fn run(language: &Language) {
    let failures = run_with(language, false);
    assert!(failures.is_empty(), "{} failing:\n{}", failures.len(), failures.join("\n"));
}

/// Runs every implemented rule of `language` whose fixtures ship a `types.json`, with the native
/// facts of the language in its place. It fails unless exactly the rules of `limited` differ: the
/// rules whose fixtures 0.12.x's native facts did not type either, each with its reason.
pub fn run_native(language: &Language, limited: &[(&str, &str)]) {
    let failures = run_with(language, true);
    let failing: Vec<&str> = failures.iter().filter_map(|failure| failure.split(": ").next()).collect();
    let expected: Vec<&str> = limited.iter().map(|(rule, _)| *rule).collect();
    assert_eq!(failing, expected, "failing from native facts:\n{}", failures.join("\n"));
}

fn run_with(language: &Language, native: bool) -> Vec<String> {
    let registry = CheckRegistry::new((language.providers)()).expect("registry");
    let known: Vec<String> = registry.names().iter().map(|n| (*n).to_owned()).collect();
    let only: Vec<String> = std::env::var("WARD_FIXTURES_CHECK")
        .map(|v| v.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let mut engine = engine(language, registry);
    if native {
        engine.native = Some(language.native.expect("native facts for the native run"));
    }
    let mut tally: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut failures = Vec::new();
    let mut pending = 0;
    let mut pending_by: BTreeMap<String, usize> = BTreeMap::new();
    let mut other = 0;
    let mut awaiting = 0;
    for rule in rules(language) {
        let check = check_of(&rule);
        let directory = fixtures_of(&rule);
        if !directory.is_dir() || (!only.is_empty() && !only.contains(&check)) {
            continue;
        }
        if native && !directory.join("types.json").is_file() {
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
        match cases(&directory, engine.extension)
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
    failures.sort();
    failures
}

/// The fixture of the unknown-type case of a rule: `unknown-type.<ext>` when the folder has one,
/// else the first violating file that reports. Returns the file and the suffix of its options.
fn unknown_type_case(engine: &Engine, directory: &Path) -> (PathBuf, String) {
    let own = directory.join(format!("unknown-type.{}", engine.extension));
    if own.is_file() {
        return (own, String::new());
    }
    let suffix = cases(directory, engine.extension)
        .into_iter()
        .map(|case| if case.is_empty() { case } else { format!("-{case}") })
        .find(|suffix| !expected(directory, suffix).is_empty())
        .expect("a violating fixture that reports");
    (directory.join(format!("violating{suffix}.{}", engine.extension)), suffix)
}

/// Every `Types` rule of `language` that is not in `source_decided` runs its unknown-type case with no
/// type fact and must report exactly the `line:column:low` lines of `expected-unknown-type.txt`
/// (#1030; no file means nothing: a type it cannot resolve gives no finding). `WARD_UNKNOWN_TYPE_WRITE=1` writes the files from what the rules report now.
pub fn run_unknown_type(language: &Language, source_decided: &[&str]) {
    let registry = CheckRegistry::new((language.providers)()).expect("registry");
    let engine = engine(language, registry);
    let write = std::env::var("WARD_UNKNOWN_TYPE_WRITE").is_ok_and(|value| value == "1");
    let mut failures = Vec::new();
    let mut checked = 0;
    for rule in rules(language)
        .into_iter()
        .filter(|rule| rule.capability() == RuleCapability::Types && !source_decided.contains(&rule.id()))
    {
        checked += 1;
        let directory = fixtures_of(&rule);
        let (file, suffix) = unknown_type_case(&engine, &directory);
        let text = fs::read_to_string(&file).expect("fixture");
        let configured = apply_options(&rule, &options_of(&directory, &suffix)).expect("options");
        let unit = SourceUnit::new(unit_name(&file), engine.language, &text).expect("unit");
        let result = engine.rules.run(&[unit], &engine.supports, std::slice::from_ref(&configured));
        assert!(result.execution_errors().is_empty() && result.not_run().is_empty(), "{} did not run", rule.id());
        let mut found: Vec<String> = result
            .findings()
            .iter()
            .filter(|finding| finding.rule_id() == rule.id())
            .map(|finding| format!("{}:{}:{}", finding.line().unwrap_or(0), finding.column().unwrap_or(0), finding.certainty().key()))
            .collect();
        found.sort();
        found.dedup();
        let expectation = directory.join("expected-unknown-type.txt");
        if write && found.is_empty() {
            let _ = fs::remove_file(&expectation);
        } else if write && found.iter().all(|line| line.ends_with(":low")) {
            fs::write(&expectation, found.join("\n") + "\n").expect("write the expectation");
        }
        match fs::read_to_string(&expectation) {
            Err(_) if found.is_empty() => {}
            Err(_) => failures.push(format!("{}: reports {found:?} with no input type and no expected-unknown-type.txt", rule.id())),
            Ok(text) => {
                let wanted: Vec<String> = text.lines().filter(|line| !line.trim().is_empty()).map(str::to_owned).collect();
                if wanted.is_empty() || wanted.iter().any(|line| !line.ends_with(":low")) {
                    failures.push(format!("{}: expected-unknown-type.txt holds a line that is not line:column:low", rule.id()));
                } else if wanted != found {
                    failures.push(format!("{}: {found:?} != {wanted:?}", rule.id()));
                }
            }
        }
    }
    assert!(checked > 0);
    assert!(failures.is_empty(), "{} of {checked}:\n{}", failures.len(), failures.join("\n"));
}
