//! A rule whose folder under `testdata/rules/{typescript,javascript}/<rule>/` holds an `expected-low.txt`
//! reports exactly those `line:column` positions with `low` certainty on its `violating` file, and
//! reports nothing, whatever the certainty, on its `passing` file. The ordinary fixture run counts `high`
//! findings only, so this is where a rule that guesses (a `low` finding) keeps its exemptions tested.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, ModifierTables, RuleEngine, RuleFile, parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::application::NODE_RULE_FILES;
use ward_lang_node::application::checks::node_providers;
use ward_lang_node::infrastructure::fragment::parse_fragment;
use ward_lang_node::infrastructure::matcher::NodeRuleMatcher;
use ward_lang_node::infrastructure::support::{javascript_support, typescript_support};

const EXTENSIONS: [&str; 2] = ["ts", "js"];

struct Modifiers {
    typescript: ModifierTable,
    javascript: ModifierTable,
}

impl ModifierTables for Modifiers {
    fn for_language(&self, language: AnalysisLanguage) -> ModifierTable {
        if language == AnalysisLanguage::TypeScript { self.typescript.clone() } else { self.javascript.clone() }
    }
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn modifier_table(name: &str) -> ModifierTable {
    let path = repository().join("crates/ward-lang-node/resources/rules/modifiers").join(name);
    parse_modifier_table(name, &fs::read_to_string(path).expect("the modifier table")).expect("modifier table")
}

fn rules() -> Vec<RuleDefinition> {
    NODE_RULE_FILES
        .iter()
        .flat_map(|(name, _)| {
            let path = repository().join("crates/ward-lang-node/resources").join(name);
            RuleFile::read(name, &fs::read_to_string(path).expect("rule file")).expect("valid rule file")
        })
        .collect()
}

fn engine() -> RuleEngine {
    let registry = CheckRegistry::new(node_providers(parse_fragment)).expect("registry");
    let modifiers = Modifiers { typescript: modifier_table("typescript.toml"), javascript: modifier_table("javascript.toml") };
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(modifiers));
    RuleEngine::new(Arc::new(NodeRuleMatcher::new(Arc::new(matcher))))
}

/// The `line:column:certainty` of each finding of `rule` on the fixture `file`.
fn findings(engine: &RuleEngine, rule: &RuleDefinition, file: &Path) -> Vec<String> {
    let text = fs::read_to_string(file).expect("a fixture");
    let name = file.file_name().expect("a name").to_string_lossy().into_owned();
    let language = *rule.languages().iter().next().expect("a language");
    let unit = SourceUnit::new(&name, language, &text).expect("unit");
    let supports = [
        typescript_support(Arc::new(TypeScriptFrontend)),
        javascript_support(Arc::new(JavaScriptFrontend)),
    ];
    let result = engine.run(std::slice::from_ref(&unit), &supports, std::slice::from_ref(rule));
    assert!(result.execution_errors().is_empty() && result.not_run().is_empty(), "{}: not run", rule.id());
    result
        .findings()
        .iter()
        .filter(|finding| finding.rule_id() == rule.id())
        .map(|finding| {
            format!("{}:{}:{}", finding.line().unwrap_or(0), finding.column().unwrap_or(0), finding.certainty().key())
        })
        .collect()
}

fn wanted(directory: &Path) -> Vec<String> {
    let text = fs::read_to_string(directory.join("expected-low.txt")).expect("expected-low.txt");
    text.lines().filter(|line| !line.trim().is_empty()).map(|line| format!("{}:low", line.trim())).collect()
}

fn fixture(directory: &Path, stem: &str) -> PathBuf {
    EXTENSIONS
        .iter()
        .map(|extension| directory.join(format!("{stem}.{extension}")))
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("{}: no {stem} fixture", directory.display()))
}

#[test]
fn a_low_finding_is_reported_on_the_violating_file_and_never_on_the_passing_file() {
    let engine = engine();
    let mut checked = 0;
    let mut failures = Vec::new();
    for rule in rules() {
        let name = rule.id().strip_prefix("ward:").expect("ward id").to_owned();
        let directory = repository().join("testdata/rules").join(name);
        if !directory.join("expected-low.txt").is_file() {
            continue;
        }
        checked += 1;
        let lows: Vec<String> = findings(&engine, &rule, &fixture(&directory, "violating"))
            .into_iter()
            .filter(|found| found.ends_with(&format!(":{}", Certainty::Low.key())))
            .collect();
        if lows != wanted(&directory) {
            failures.push(format!("{}: low findings of violating {lows:?} != {:?}", rule.id(), wanted(&directory)));
        }
        let passing = findings(&engine, &rule, &fixture(&directory, "passing"));
        if !passing.is_empty() {
            failures.push(format!("{}: passing reports {passing:?}", rule.id()));
        }
    }
    assert!(checked > 0, "no rule folder holds an expected-low.txt");
    assert!(failures.is_empty(), "{} failing:\n{}", failures.len(), failures.join("\n"));
}
