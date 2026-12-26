//! What every fixture run of a language shares: the options of a case, the names of its cases and the
//! expected positions beside it. A fixture test includes this file with `#[path]` at the root of its
//! crate, as `rule_fixtures`, with the files it needs of `rule_fixtures_case.rs`,
//! `rule_fixtures_rules.rs`, `rule_fixtures_sweep.rs`, `rule_fixtures_views.rs` and
//! `rule_fixtures_unknown.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use toml::Value;
use ward_analysis_api::domain::ir::AnalysisFinding;
use ward_analysis_engine::domain::rule::{OptionValue, RuleDefinition, apply_options};

fn option_value(value: &Value) -> OptionValue {
    match value {
        Value::Integer(n) => OptionValue::Integer(*n),
        Value::Float(f) => OptionValue::Float(*f),
        Value::Boolean(b) => OptionValue::Boolean(*b),
        Value::Array(items) => OptionValue::List(items.iter().map(option_value).collect()),
        Value::Table(table) => OptionValue::Table(table.iter().map(|(k, v)| (k.clone(), option_value(v))).collect()),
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

/// The rule with the options of `options<suffix>.toml` beside the fixtures, if there is one.
pub fn configured(rule: &RuleDefinition, directory: &Path, suffix: &str) -> RuleDefinition {
    apply_options(rule, &options_of(directory, suffix)).expect("options")
}

/// The lines of `expected<suffix>.txt`: the positions the case must report.
pub fn expected(directory: &Path, suffix: &str) -> Vec<String> {
    fs::read_to_string(directory.join(format!("expected{suffix}.txt")))
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// The suffix of the files of a case: nothing for the case with no name, else `-<case>`.
pub fn case_suffix(case: &str) -> String {
    if case.is_empty() { String::new() } else { format!("-{case}") }
}

/// The sorted names `<case>` of the `violating-<case>.<extension>` and `passing-<case>.<extension>`
/// files of a folder.
pub fn case_names(directory: &Path, extensions: &[&str]) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| {
            let (stem, extension) = name.rsplit_once('.')?;
            let case = stem.strip_prefix("violating-").or_else(|| stem.strip_prefix("passing-"))?;
            extensions.contains(&extension).then(|| case.to_owned())
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

/// The folder of the fixtures of a rule, under `testdata/rules` of the repository.
pub fn fixtures_dir(repository: &Path, rule: &RuleDefinition) -> PathBuf {
    let name = rule.id().strip_prefix("ward:").expect("ward id");
    repository.join("testdata/rules").join(name)
}

/// The `line:column` of a finding.
pub fn position(finding: &AnalysisFinding) -> String {
    format!("{}:{}", finding.line().unwrap_or(0), finding.column().unwrap_or(0))
}
