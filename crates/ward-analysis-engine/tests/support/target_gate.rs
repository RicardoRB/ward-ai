//! The target-version gate of `ward check` for the corpus tests (#1233): a rule with a lowest
//! language version reports in a file only when the build file of the corpus project that holds
//! it declares that version, so the committed reports and labels mirror a real run. A corpus test
//! includes this file with `#[path]`.

use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage};
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_native_gates::application::target_version::for_rules;
use ward_native_gates::domain::target_version::TargetVersions;
use ward_native_gates::infrastructure::target_version::FileTargetVersions;

/// The corpus projects: the prefix their files carry in the report, and their folder.
struct Projects(Vec<(String, PathBuf)>);

impl TargetVersions for Projects {
    fn detect(&self, _: &Path, language: AnalysisLanguage, file: &str) -> Option<u32> {
        let (prefix, root) = self.0.iter().find(|(prefix, _)| file.starts_with(prefix.as_str()))?;
        FileTargetVersions.detect(root, language, &file[prefix.len()..])
    }
}

/// The findings the target version of their file allows; `projects` pairs a prefix of the file
/// paths (empty for one project) with the folder of the project.
pub fn gated(findings: Vec<AnalysisFinding>, rules: &[RuleDefinition], projects: Vec<(String, PathBuf)>) -> Vec<AnalysisFinding> {
    for_rules(findings, rules, &|_| None, Path::new(""), &Projects(projects))
}
