//! Every implemented C# rule on its `violating` and `passing` fixtures.
use super::common::{engine, repository, rules};
use super::project::{fixture_folder, supports_for};
use crate::rule_fixtures::{case_names, fixtures_dir, position};
use crate::rule_fixtures_case::{CaseRunner, run_case};
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_engine::application::rule::{FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::check::is_generated_source;
use ward_analysis_engine::domain::rule::{ProjectFiles, RuleDefinition, is_wanted};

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
        let folder = support_folder(file);
        let files = project_files(&folder, &name, &self.engine.1);
        units.extend(if files.is_some() { project_units(&folder) } else { support_units(file) });
        let rules = std::slice::from_ref(rule);
        let supports = supports_for(&self.engine, file, rule, &units);
        let result = self.engine.0.run(&units, &supports, rules);
        if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
            return Err(format!("not run: {:?} {:?}", result.execution_errors(), result.not_run()));
        }
        let project = self.engine.0.run_project_with_files(&units, &supports, rules, &files.unwrap_or_else(ProjectFiles::empty));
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

/// The folder beside the fixture that holds the other files of its project: `support-<case>/`, or
/// `support/` for the case with no name.
fn support_folder(file: &Path) -> PathBuf {
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    file.with_file_name(stem.split_once('-').map_or("support".to_owned(), |(_, case)| format!("support-{case}")))
}

/// The other files of the project a case is built in: the `.cs` files of its support folder. Findings
/// of those files are not compared.
fn support_units(file: &Path) -> Vec<SourceUnit> {
    let folder = support_folder(file);
    let name = folder.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let Ok(entries) = fs::read_dir(&folder) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|e| e == "cs")).collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let text = fs::read_to_string(path).expect("support file");
            SourceUnit::new(format!("{name}/{}", path.file_name().and_then(|n| n.to_str()).unwrap_or_default()), AnalysisLanguage::CSharp, text).expect("unit")
        })
        .collect()
}

/// The paths below `folder`, relative to it, in order.
fn below(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path.strip_prefix(folder).expect("below").to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}

/// A support folder with a `.csproj` is the root of the project the fixture stands in: its files are
/// beside the fixture. This is its view of the files, as the gate gives it to a project check.
fn project_files(folder: &Path, fixture: &str, supports: &[FrontendSupport]) -> Option<ProjectFiles> {
    let paths = below(folder);
    if !paths.iter().any(|path| path.ends_with(".csproj")) {
        return None;
    }
    let wanted = supports.iter().flat_map(|support| support.manifests().iter().cloned()).collect();
    let texts = paths.iter().filter(|path| is_wanted(&wanted, path)).map(|path| (path.clone(), fs::read_to_string(folder.join(path)).expect("manifest"))).collect();
    let existing = paths.into_iter().chain([fixture.to_owned()]).collect();
    Some(ProjectFiles::with_existing(texts, existing))
}

/// The `.cs` files of a project layout that the gate reads: all but the generated ones.
fn project_units(folder: &Path) -> Vec<SourceUnit> {
    below(folder)
        .into_iter()
        .filter(|path| path.ends_with(".cs"))
        .filter_map(|path| {
            let text = fs::read_to_string(folder.join(&path)).expect("support file");
            (!is_generated_source(&path, &text)).then(|| SourceUnit::new(&path, AnalysisLanguage::CSharp, &text).expect("unit"))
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

/// A fixture is named after its case, so the names that hang on the file name are checked here.
#[test]
fn a_file_may_carry_the_name_of_its_class_or_of_a_partial_type() {
    let (engine, supports) = engine();
    let rules: Vec<_> = rules().into_iter().filter(|rule| rule.id() == "ward:csharp/file-name-first-type").collect();
    let reported = |name: &str, text: &str| {
        let unit = SourceUnit::new(name, AnalysisLanguage::CSharp, text).expect("unit");
        !engine.run(&[unit], &supports, &rules).findings().is_empty()
    };
    let class_after_interface = "public interface IFoo { }\npublic class Foo { }\n";
    let partial_after_enum = "public enum Mode { }\npublic partial class Reader { }\n";
    assert!(!reported("Foo.cs", class_after_interface));
    assert!(reported("Bar.cs", class_after_interface));
    assert!(!reported("Reader.cs", partial_after_enum));
    assert!(reported("Writer.cs", partial_after_enum));
}
