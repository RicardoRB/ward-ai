//! A rule whose decision depends on a type reports nothing for a type it cannot resolve (#1030;
//! owner decision 2026-12-11: partial type facts stay silent) and never a `high` finding. Every
//! Java rule with capability `Types` runs its first violating fixture with no type facts and must
//! report exactly the positions of `expected-unknown-type.txt` in its fixture folder
//! (`line:column:low`, the deliberate low guesses of the rule itself), or nothing when it has none. The rules of `SYNTACTIC`
//! decide on what the source says, so their findings stay `high` and they have no such file.
//! `WARD_UNKNOWN_TYPE_WRITE=1` writes the files from what the rules report now.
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
use ward_analysis_engine::domain::rule::{OptionValue, RuleCapability, RuleDefinition, apply_options};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::application::JVM_RULE_FILES;
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::domain::flow::JavaControlFlow;

/// `Types` rules whose decision does not rest on a resolved type: the null flow and nullness rules
/// follow `null` literals and the annotations written in the file, and the others read a
/// constructor or a package name written in the source.
const SYNTACTIC: [&str; 45] = [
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
    "ward:java/unbox-nullable",
    "ward:java/dereference-nullable",
    "ward:java/assign-nullable-to-nonnull-array",
    "ward:java/cast-to-nonnull-arg-nonnull",
    "ward:java/switch-expression-nullable",
    "ward:java/field-no-init",
    "ward:java/nonnull-field-read-before-init",
    "ward:java/wrong-override-return",
    "ward:java/wrong-override-param",
    "ward:java/wrong-override-precondition",
    "ward:java/wrong-override-postcondition",
    "ward:java/annotation-value-invalid",
    "ward:java/postcondition-not-satisfied",
    "ward:java/precondition-not-satisfied",
    "ward:java/nullable-on-wrong-nested-class-level",
    "ward:java/nullable-varargs-unsupported",
    "ward:java/get-on-empty-optional",
    "ward:java/assign-generic-nullable",
    "ward:java/pass-nullable-generic",
    "ward:java/return-nullable-generic",
    "ward:java/wrong-override-return-generic",
    "ward:java/wrong-override-param-generic",
    "ward:java/type-parameter-cannot-be-nullable",
    "ward:java/generic-inference-failure",
    "ward:java/unrecognized-nullness-annotation-location",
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

/// The Java engine with no type facts at all.
fn engine() -> (RuleEngine, Vec<FrontendSupport>) {
    let path = repository().join("crates/ward-lang-jvm/resources/rules/modifiers/java.toml");
    let text = fs::read_to_string(path).expect("the modifier table");
    let table = parse_modifier_table("java.toml", &text).expect("modifier table");
    let registry = CheckRegistry::new(java_providers()).expect("registry");
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(JavaModifiers(table)));
    let frontend = Arc::new(JavaFrontend) as Arc<dyn LanguageFrontend>;
    let support = FrontendSupport::new(AnalysisLanguage::Java, frontend)
        .with_flow(Arc::new(JavaControlFlow))
        .with_capabilities([RuleCapability::Taint, RuleCapability::Dataflow, RuleCapability::Cfg]);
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

/// The fixture of the unknown-type case: `unknown-type.java` when the folder has one (a violating
/// file that needs a type is not always the first), else the first violating file that reports.
/// Returns the file and the suffix of its options.
fn unknown_type_case(directory: &Path) -> (PathBuf, String) {
    let own = directory.join("unknown-type.java");
    if own.is_file() {
        return (own, String::new());
    }
    let suffix = cases(directory)
        .into_iter()
        .find(|suffix| fs::read_to_string(directory.join(format!("expected{suffix}.txt"))).is_ok_and(|text| !text.trim().is_empty()))
        .expect("a violating fixture that reports");
    (directory.join(format!("violating{suffix}.java")), suffix)
}

/// What the rule reports on its unknown-type case with no type fact, as `line:column:certainty`.
fn reported(engine: &(RuleEngine, Vec<FrontendSupport>), rule: &RuleDefinition, directory: &Path) -> Vec<String> {
    let (file, suffix) = unknown_type_case(directory);
    let text = fs::read_to_string(file).expect("fixture");
    let configured = apply_options(rule, &options_of(directory, &suffix)).expect("options");
    let unit = SourceUnit::new(unit_name(directory, &suffix), AnalysisLanguage::Java, &text).expect("unit");
    let result = engine.0.run(std::slice::from_ref(&unit), &engine.1, std::slice::from_ref(&configured));
    assert!(result.execution_errors().is_empty() && result.not_run().is_empty(), "{} did not run", rule.id());
    let mut lines: Vec<String> = result
        .findings()
        .iter()
        .filter(|finding| finding.rule_id() == rule.id())
        .map(|finding| format!("{}:{}:{}", finding.line().unwrap_or(0), finding.column().unwrap_or(0), finding.certainty().key()))
        .collect();
    lines.sort();
    lines.dedup();
    lines
}

#[test]
fn a_java_types_rule_reports_nothing_but_listed_low_findings_when_the_type_is_unknown() {
    let rules: Vec<RuleDefinition> = JVM_RULE_FILES
        .iter()
        .filter(|(name, _)| !name.starts_with("rules/modifiers/"))
        .flat_map(|(name, text)| RuleFile::read(name, text).expect("valid rule file"))
        .filter(|rule| rule.covers(AnalysisLanguage::Java) && rule.capability() == RuleCapability::Types && !SYNTACTIC.contains(&rule.id()))
        .collect();
    let engine = engine();
    let write = std::env::var("WARD_UNKNOWN_TYPE_WRITE").is_ok_and(|value| value == "1");
    let mut failures = Vec::new();
    for rule in &rules {
        let directory = repository().join("testdata/rules").join(rule.id().strip_prefix("ward:").expect("ward id"));
        let file = directory.join("expected-unknown-type.txt");
        let found = reported(&engine, rule, &directory);
        if write && found.is_empty() {
            let _ = fs::remove_file(&file);
        } else if write && found.iter().all(|line| line.ends_with(":low")) {
            fs::write(&file, found.join("\n") + "\n").expect("write the expectation");
        }
        match fs::read_to_string(&file) {
            Err(_) if found.is_empty() => {}
            Err(_) => failures.push(format!("{}: reports {found:?} with no input type and no expected-unknown-type.txt", rule.id())),
            Ok(text) => {
                let expected: Vec<String> = text.lines().filter(|line| !line.trim().is_empty()).map(str::to_owned).collect();
                if expected.is_empty() || expected.iter().any(|line| !line.ends_with(":low")) {
                    failures.push(format!("{}: expected-unknown-type.txt holds a line that is not line:column:low", rule.id()));
                } else if expected != found {
                    failures.push(format!("{}: {found:?} != {expected:?}", rule.id()));
                }
            }
        }
    }
    assert!(!rules.is_empty());
    assert!(failures.is_empty(), "{} of {}:\n{}", failures.len(), rules.len(), failures.join("\n"));
}
