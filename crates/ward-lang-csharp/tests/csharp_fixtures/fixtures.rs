//! Every implemented C# rule on its `violating` and `passing` fixtures.
use super::common::{engine, repository, rules};
use super::project::{fixture_folder, supports_for};
use crate::rule_fixtures::{case_names, fixtures_dir, position};
use crate::rule_fixtures_case::{CaseRunner, run_case};
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_engine::application::rule::{FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::rule::RuleDefinition;

/// The engine over the C# rules.
struct CSharp {
    engine: (RuleEngine, Vec<FrontendSupport>),
}

impl CaseRunner for CSharp {
    fn extensions(&self) -> &[&str] {
        &["cs"]
    }

    fn cases(&self, directory: &Path) -> Vec<String> {
        let mut found = case_names(directory, self.extensions());
        found.insert(0, String::new());
        found
    }

    fn positions(&self, rule: &RuleDefinition, file: &Path) -> Result<Vec<String>, String> {
        let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let name = file.file_name().expect("name").to_string_lossy().into_owned();
        let name = fixture_folder(file).map_or(name.clone(), |folder| format!("{folder}/{name}"));
        let mut units = vec![SourceUnit::new(&name, AnalysisLanguage::CSharp, &text).expect("unit")];
        units.extend(support_units(file));
        let rules = std::slice::from_ref(rule);
        let supports = supports_for(&self.engine, file, rule, &units);
        let result = self.engine.0.run(&units, &supports, rules);
        if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
            return Err(format!("not run: {:?} {:?}", result.execution_errors(), result.not_run()));
        }
        let project = self.engine.0.run_project(&units, &supports, rules);
        let duplicates = self.engine.0.run_duplicates(&units, &supports, rules);
        Ok(result
            .findings()
            .iter()
            .chain(project.iter())
            .chain(duplicates.iter())
            .filter(|f| f.rule_id() == rule.id() && f.file().is_none_or(|path| path == name))
            .map(|f| {
                let low = if f.certainty() == Certainty::Low { ":low" } else { "" };
                format!("{}{low}", position(f))
            })
            .collect())
    }
}

/// The other files of the project a case is built in: the `.cs` files of `support-<case>/` (or `support/`
/// for the case with no name) beside the fixture. Findings of those files are not compared.
fn support_units(file: &Path) -> Vec<SourceUnit> {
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

#[test]
pub fn every_csharp_rule_matches_its_fixtures() {
    let runner = CSharp { engine: engine() };
    let mut failures = Vec::new();
    let mut ran = 0;
    for rule in rules() {
        let directory = fixtures_dir(&repository(), &rule);
        assert!(directory.is_dir(), "{} has no fixtures", rule.id());
        ran += 1;
        if let Some(why) = runner.cases(&directory).iter().find_map(|c| run_case(&runner, &rule, &directory, c)) {
            failures.push(format!("{}: {why}", rule.id()));
        }
    }
    assert_eq!(ran, 487, "every C# rule has fixtures");
    assert!(failures.is_empty(), "{} failing:\n{}", failures.len(), failures.join("\n"));
}
