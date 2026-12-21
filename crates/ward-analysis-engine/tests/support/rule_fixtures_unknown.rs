//! The unknown-type contract of the fixtures: a rule that reads types and finds none reports nothing
//! but its own listed `low` findings (#1030). A fixture test includes this file with `#[path]` at the
//! root of its crate, as `rule_fixtures_unknown`, and implements `UnknownTypes`.
//! `WARD_UNKNOWN_TYPE_WRITE=1` writes the expectation files from what the rules report now.

use crate::rule_fixtures::{case_suffix, configured, expected, fixtures_dir, position};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_engine::application::rule::{FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition, RuleRunResult};

/// How a language reports a `Types` rule with no type fact.
pub trait UnknownTypes {
    /// The sorted `line:column:certainty` of what `rule` reports on its unknown-type case with no
    /// type fact; `directory` holds its fixtures.
    fn found(&self, rule: &RuleDefinition, directory: &Path) -> Vec<String>;
}

/// The fixture of the unknown-type case of a rule: `unknown-type.<ext>` when the folder has one,
/// else the first violating file that reports. `cases` are the cases of the folder and `fixture`
/// finds the file `<stem>.<ext>` of the folder. Returns the file and the suffix of its options.
pub fn unknown_type_case(directory: &Path, cases: Vec<String>, fixture: impl Fn(&str) -> Option<PathBuf>) -> (PathBuf, String) {
    if let Some(own) = fixture("unknown-type") {
        return (own, String::new());
    }
    let suffix = cases
        .iter()
        .map(|case| case_suffix(case))
        .find(|suffix| !expected(directory, suffix).is_empty())
        .expect("a violating fixture that reports");
    (fixture(&format!("violating{suffix}")).expect("the violating fixture"), suffix)
}

/// The `Types` rules among `rules`.
pub fn types_rules(rules: Vec<RuleDefinition>) -> Vec<RuleDefinition> {
    rules.into_iter().filter(|rule| rule.capability() == RuleCapability::Types).collect()
}

/// The `line:column:certainty` of each finding `rule`, configured by the options of `suffix` beside
/// its fixtures in `directory`, reports on `unit` with the frontends `supports`.
pub fn reported_on(engine: &RuleEngine, supports: &[FrontendSupport], unit: SourceUnit, rule: &RuleDefinition, directory: &Path, suffix: &str) -> Vec<String> {
    let configured = configured(rule, directory, suffix);
    let result = engine.run(&[unit], supports, std::slice::from_ref(&configured));
    assert!(result.execution_errors().is_empty() && result.not_run().is_empty(), "{} did not run", rule.id());
    certainty_keys(&result, rule.id())
}

/// The `line:column:certainty` of each finding of `rule_id`, sorted, each once.
fn certainty_keys(result: &RuleRunResult, rule_id: &str) -> Vec<String> {
    let mut found: Vec<String> = result
        .findings()
        .iter()
        .filter(|finding| finding.rule_id() == rule_id)
        .map(|finding| format!("{}:{}", position(finding), finding.certainty().key()))
        .collect();
    found.sort();
    found.dedup();
    found
}

/// Writes the expectation file from what the rule reports, when `WARD_UNKNOWN_TYPE_WRITE=1`.
fn rewrite_expectation(expectation: &Path, found: &[String]) {
    if !std::env::var("WARD_UNKNOWN_TYPE_WRITE").is_ok_and(|value| value == "1") {
        return;
    }
    if found.is_empty() {
        match fs::remove_file(expectation) {
            Err(error) if error.kind() != ErrorKind::NotFound => panic!("{}: {error}", expectation.display()),
            _ => {}
        }
    } else if found.iter().all(|line| line.ends_with(":low")) {
        fs::write(expectation, found.join("\n") + "\n").expect("write the expectation");
    }
}

/// Why the findings of a rule with no type fact differ from its expectation file, if they do.
fn unknown_type_failure(id: &str, found: &[String], expectation: &Path) -> Option<String> {
    let Ok(text) = fs::read_to_string(expectation) else {
        return (!found.is_empty())
            .then(|| format!("{id}: reports {found:?} with no input type and no expected-unknown-type.txt"));
    };
    let wanted: Vec<String> = text.lines().filter(|line| !line.trim().is_empty()).map(str::to_owned).collect();
    if wanted.is_empty() || wanted.iter().any(|line| !line.ends_with(":low")) {
        Some(format!("{id}: expected-unknown-type.txt holds a line that is not line:column:low"))
    } else if wanted != found {
        Some(format!("{id}: {found:?} != {wanted:?}"))
    } else {
        None
    }
}

/// Every `Types` rule runs its unknown-type case with no type fact and must report exactly the
/// `line:column:low` lines of `expected-unknown-type.txt` (no file: nothing).
pub fn run_unknown_type(runner: &impl UnknownTypes, rules: &[RuleDefinition], repository: &Path) {
    let mut failures = Vec::new();
    for rule in rules {
        let directory = fixtures_dir(repository, rule);
        let found = runner.found(rule, &directory);
        let expectation = directory.join("expected-unknown-type.txt");
        rewrite_expectation(&expectation, &found);
        failures.extend(unknown_type_failure(rule.id(), &found, &expectation));
    }
    assert!(!rules.is_empty());
    assert!(failures.is_empty(), "{} of {}:\n{}", failures.len(), rules.len(), failures.join("\n"));
}
