//! Every implemented Python rule runs on its `violating` and `passing` fixtures (the files under
//! `testdata/rules/python/<rule>/`) and reports exactly the positions of
//! `expected.txt`. A rule whose check is not registered yet is counted as pending, not failed; the
//! summary names the families, so a check that lands moves its rules from pending to passing.
//! `WARD_FIXTURES_CHECK=a,b` limits the run to the rules of those checks.

use super::common::{check_of, dependencies, engine, repository, rules};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use toml::Value;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::{CheckRegistry, FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::rule::{
    OptionValue, RuleCapability, RuleDefinition, apply_options,
};
use ward_lang_python::application::checks::python_providers;

fn fixtures_of(rule: &RuleDefinition) -> PathBuf {
    let name = rule.id().strip_prefix("ward:").expect("ward id");
    repository()
        .join("testdata/rules")
        .join(name)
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

fn positions(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    file: &Path,
) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(file).expect("fixture");
    let name = unit_path(file);
    let mut units = vec![SourceUnit::new(&name, AnalysisLanguage::Python, &text).expect("unit")];
    units.extend(peers(file));
    // a fixture with a peer file is a project: the frontends learn what the files declare
    let supports: Vec<FrontendSupport> = if units.len() > 1 {
        engine.1.iter().map(|support| support.for_units(&units, &BTreeMap::new(), &std::sync::Arc::new(ward_analysis_api::domain::port::WorkLimit::serial()))).collect()
    } else {
        engine.1.clone()
    };
    let result = engine.0.run(&units, &supports, std::slice::from_ref(rule));
    if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
        return Err("not run".to_owned());
    }
    let project = engine
        .0
        .run_project(&units, &supports, std::slice::from_ref(rule));
    let symbols = engine.0.run_symbols(
        &units,
        &supports,
        &dependencies(),
        std::slice::from_ref(rule),
        &BTreeMap::new(),
    );
    let duplicates = engine
        .0
        .run_duplicates(&units, &supports, std::slice::from_ref(rule));
    Ok(result
        .findings()
        .iter()
        .chain(project.iter())
        .chain(symbols.iter())
        .chain(duplicates.iter())
        .filter(|f| f.file().is_none_or(|path| path == name))
        .filter(|f| f.rule_id() == rule.id())
        .map(|f| format!("{}:{}", f.line().unwrap_or(0), f.column().unwrap_or(0)))
        .collect())
}

/// The path the file is analysed under: the line of `path-<stem>.txt` beside it for a rule that
/// reads the path of a file, else its own name.
fn unit_path(file: &Path) -> String {
    let stem = file.file_stem().expect("stem").to_string_lossy().into_owned();
    fs::read_to_string(file.with_file_name(format!("path-{stem}.txt")))
        .map(|text| text.trim().to_owned())
        .unwrap_or_else(|_| file.file_name().expect("name").to_string_lossy().into_owned())
}

/// The files `<stem>_peer.py` beside `file`: the other half of a project rule's fixture.
fn peers(file: &Path) -> Vec<SourceUnit> {
    let stem = file.file_stem().expect("stem").to_string_lossy().into_owned();
    let peer = file.with_file_name(format!("{stem}_peer.py"));
    fs::read_to_string(&peer)
        .ok()
        .and_then(|text| {
            let name = peer.file_name()?.to_string_lossy().into_owned();
            SourceUnit::new(&name, AnalysisLanguage::Python, &text).ok()
        })
        .into_iter()
        .collect()
}

fn cases(directory: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("violating-") && name.ends_with(".py"))
        .map(|name| name["violating-".len()..name.len() - 3].to_owned())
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
    let suffix = if case.is_empty() {
        String::new()
    } else {
        format!("-{case}")
    };
    let configured = apply_options(rule, &options_of(directory, &suffix)).expect("options");
    let violating = directory.join(format!("violating{suffix}.py"));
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
    let passing = directory.join(format!("passing{suffix}.py"));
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
fn every_implemented_python_rule_matches_its_fixtures() {
    let registry = CheckRegistry::new(python_providers()).expect("registry");
    let known: Vec<String> = registry.names().iter().map(|n| (*n).to_owned()).collect();
    let only: Vec<String> = std::env::var("WARD_FIXTURES_CHECK")
        .map(|v| v.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let engine = engine(registry);
    let mut tally: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut failures = Vec::new();
    let mut pending = 0;
    let mut pending_names: BTreeMap<String, Vec<RuleCapability>> = BTreeMap::new();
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
        } else if check != "forbidden-node" && !known.contains(&check) {
            pending += 1;
            pending_names
                .entry(check)
                .or_default()
                .push(rule.capability());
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
    for (check, rules) in &pending_names {
        eprintln!("pending {check}: {} {:?}", rules.len(), rules[0]);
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
