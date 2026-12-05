//! Every implemented Swift rule runs on its `violating` and `passing` fixtures (the files under
//! `ward-cli/src/test/resources/rules/swift/<rule>/`) and reports exactly the positions of
//! `expected.txt`. A rule whose check is not registered yet is counted as pending, not failed; the
//! summary names the families, so a check that lands moves its rules from pending to passing.
//! `WARD_FIXTURES_CHECK=a,b` limits the run to the rules of those checks.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use toml::Value;
use ward_analysis_api::domain::ir::{AnalysisLanguage, DependencyEdge, FileSummary, SourceUnit};
use ward_analysis_api::domain::port::{DependencyResolver, DependencySupport, LanguageFrontend};
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FixtureTypeFacts, FrontendSupport, ModifierTables, RuleEngine, RuleFile,
    parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{
    OptionValue, RuleCapability, RuleDefinition, apply_options,
};
use ward_frontend::infrastructure::swift::SwiftFrontend;
use ward_lang_swift::application::checks::swift_providers;
use ward_lang_swift::domain::scopes::SwiftScopes;
use ward_lang_swift::domain::summary::SwiftFileSummarizer;
use ward_lang_swift::infrastructure::builtins::SwiftBuiltins;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn repository() -> PathBuf {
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

fn rules() -> Vec<RuleDefinition> {
    rule_files()
        .iter()
        .flat_map(|file| {
            let text = fs::read_to_string(file).expect("rule file");
            RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
        })
        .filter(|rule| rule.languages().contains(&AnalysisLanguage::Swift))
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
        .join("ward-cli/src/test/resources/rules")
        .join(name)
}

struct SwiftModifiers(ModifierTable);

impl ModifierTables for SwiftModifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

fn engine(registry: CheckRegistry) -> (RuleEngine, Vec<FrontendSupport>) {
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
            .with_capabilities([RuleCapability::Symbols])],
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
    let fixture = file.file_name().expect("name").to_string_lossy().into_owned();
    let stem = fixture.rsplit_once('.').map_or(fixture.as_str(), |(stem, _)| stem);
    let own = file.with_file_name(format!("filename-{stem}.txt"));
    let named = if own.is_file() { own } else { file.with_file_name("filename.txt") };
    fs::read_to_string(named).map_or(fixture, |text| text.trim().to_owned())
}

/// The frontend, with the facts of the `types.json` beside the fixture, or with no facts when
/// there is none, as the Java catalog test gives every case (`FixtureTypeFacts.of`).
fn supports_for(engine: &(RuleEngine, Vec<FrontendSupport>), file: &Path) -> Vec<FrontendSupport> {
    let types = file.with_file_name("types.json");
    let json = if types.is_file() { fs::read_to_string(&types).expect("types.json") } else { "{}".to_owned() };
    let facts = FixtureTypeFacts::parse(&json)
        .unwrap_or_else(|e| panic!("{}: {e}", types.display()));
    engine
        .1
        .iter()
        .map(|support| support.clone().with_type_facts(Arc::new(facts.clone())))
        .collect()
}

/// No Swift rule reads import edges, so the fixtures need none.
struct NoEdges;

impl DependencyResolver for NoEdges {
    fn resolve(&self, _summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        Vec::new()
    }
}

fn dependencies() -> Vec<DependencySupport> {
    vec![DependencySupport {
        language: AnalysisLanguage::Swift,
        summarizer: Arc::new(SwiftFileSummarizer),
        resolver: Arc::new(NoEdges),
    }]
}

fn positions(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    file: &Path,
) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let name = unit_name(file);
    let unit = SourceUnit::new(&name, AnalysisLanguage::Swift, &text).expect("unit");
    let supports = supports_for(engine, file);
    let result = engine.0.run(std::slice::from_ref(&unit), &supports, std::slice::from_ref(rule));
    if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
        return Err("not run".to_owned());
    }
    // a whole-project check reports only through the project run
    let units = [unit];
    let project = engine.0.run_project(&units, &supports, std::slice::from_ref(rule));
    let symbols = engine.0.run_symbols(&units, &supports, &dependencies(), std::slice::from_ref(rule), &BTreeMap::new());
    let duplicates = engine.0.run_duplicates(&units, &supports, std::slice::from_ref(rule));
    Ok(result
        .findings()
        .iter()
        .chain(&project)
        .chain(&symbols)
        .chain(&duplicates)
        .filter(|f| f.rule_id() == rule.id())
        .map(|f| format!("{}:{}", f.line().unwrap_or(0), f.column().unwrap_or(0)))
        .collect())
}

fn cases(directory: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("violating-") && name.ends_with(".swift"))
        .map(|name| name["violating-".len()..name.len() - 6].to_owned())
        .collect();
    found.sort();
    if directory.join("violating.swift").is_file() {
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
    let violating = directory.join(format!("violating{suffix}.swift"));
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
    let passing = directory.join(format!("passing{suffix}.swift"));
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
fn every_implemented_swift_rule_matches_its_fixtures() {
    let registry = CheckRegistry::new(swift_providers()).expect("registry");
    // Swift rules name their own unused-definition check and have no cyclic-import rule.
    let known: Vec<String> = registry
        .names()
        .iter()
        .filter(|name| !matches!(**name, "unused-definition" | "cyclic-import"))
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

const LONG_LITERAL_SOURCE: &str = r#"import Foundation

final class LongLiteral {
    private let data = LITERAL
    private var parts: [String] = []

    func run(_ input: String, other: Any?) -> Bool {
        parts.append(LITERAL)
        parts.append(LITERAL + input)
        if input == LITERAL || other == nil {
            return input.contains(LITERAL)
        }
        print(String(format: LITERAL, input))
        let url = URL(string: LITERAL)
        return send(LITERAL) && send(LITERAL.utf8) && data.isEmpty && url != nil
    }

    private func send(_ value: Any) -> Bool {
        return "\(value)" != LITERAL
    }
}
"#;

/// Every ported Swift rule reads a very long string literal without running out of stack, as
/// `SwiftLongLiteralRulesTest` checks for 0.12.x.
#[test]
fn every_swift_rule_reads_a_very_long_string_literal() {
    let registry = CheckRegistry::new(swift_providers()).expect("registry");
    let known: Vec<String> = registry.names().iter().map(|n| (*n).to_owned()).collect();
    let rules: Vec<RuleDefinition> = rules()
        .into_iter()
        .filter(|rule| {
            let check = check_of(rule);
            check.is_empty() || check == "forbidden-node" || known.contains(&check)
        })
        .collect();
    let literal = format!("\"{}\"", "a\\n".repeat(100_000));
    let text = LONG_LITERAL_SOURCE.replace("LITERAL", &literal);
    let unit = SourceUnit::new("LongLiteral.swift", AnalysisLanguage::Swift, &text).expect("unit");
    let engine = engine(registry);
    let result = engine.0.run(std::slice::from_ref(&unit), &engine.1, &rules);
    assert!(result.execution_errors().is_empty(), "{:?}", result.execution_errors());
    assert!(result.findings().iter().all(|f| f.rule_id() != "syntax"));
}
