//! Every implemented C# rule on its `violating` and `passing` fixtures.
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_engine::application::rule::{FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::rule::{RuleDefinition, apply_options};
use super::common::{repository, rules, engine, options_of};
use super::project::{fixture_folder, supports_for};

pub fn positions(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    file: &Path,
) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let name = file.file_name().expect("name").to_string_lossy().into_owned();
    let name = fixture_folder(file).map_or(name.clone(), |folder| format!("{folder}/{name}"));
    let mut units = vec![SourceUnit::new(&name, AnalysisLanguage::CSharp, &text).expect("unit")];
    units.extend(support_units(file));
    let rules = std::slice::from_ref(rule);
    let supports = supports_for(engine, file, rule, &units);
    let result = engine.0.run(&units, &supports, rules);
    if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
        return Err(format!(
            "not run: {:?} {:?}",
            result.execution_errors(),
            result.not_run()
        ));
    }
    let duplicates = engine.0.run_duplicates(&units, &supports, rules);
    Ok(result
        .findings()
        .iter()
        .chain(duplicates.iter())
        .filter(|f| f.rule_id() == rule.id() && f.file().is_none_or(|path| path == name))
        .map(|f| {
            let low = if f.certainty() == Certainty::Low { ":low" } else { "" };
            format!("{}:{}{low}", f.line().unwrap_or(0), f.column().unwrap_or(0))
        })
        .collect())
}

/// The other files of the project a case is built in: the `.cs` files of `support-<case>/` (or `support/`
/// for the case with no name) beside the fixture. Findings of those files are not compared.
pub fn support_units(file: &Path) -> Vec<SourceUnit> {
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let folder = stem.split_once('-').map_or("support".to_owned(), |(_, case)| format!("support-{case}"));
    let Ok(entries) = fs::read_dir(file.with_file_name(&folder)) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|e| e == "cs")).collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let text = fs::read_to_string(path).expect("support file");
            SourceUnit::new(format!("{folder}/{}", path.file_name().and_then(|n| n.to_str()).unwrap_or_default()), AnalysisLanguage::CSharp, &text).expect("unit")
        })
        .collect()
}

pub fn cases(directory: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| name.strip_prefix("violating-").and_then(|rest| rest.strip_suffix(".cs")).map(str::to_owned))
        .collect();
    found.sort();
    found.insert(0, String::new());
    found
}

pub fn expected(directory: &Path, suffix: &str) -> Vec<String> {
    fs::read_to_string(directory.join(format!("expected{suffix}.txt")))
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// `None` when the case passes, else what differed.
pub fn run_case(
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
pub fn every_csharp_rule_matches_its_fixtures() {
    let engine = engine();
    let mut failures = Vec::new();
    let mut ran = 0;
    for rule in rules() {
        let name = rule.id().strip_prefix("ward:").expect("ward id");
        let directory = repository().join("testdata/rules").join(name);
        assert!(directory.is_dir(), "{} has no fixtures", rule.id());
        ran += 1;
        if let Some(why) = cases(&directory)
            .iter()
            .find_map(|c| run_case(&engine, &rule, &directory, c))
        {
            failures.push(format!("{}: {why}", rule.id()));
        }
    }
    assert_eq!(ran, 483, "every C# rule has fixtures");
    assert!(failures.is_empty(), "{} failing:\n{}", failures.len(), failures.join("\n"));
}
