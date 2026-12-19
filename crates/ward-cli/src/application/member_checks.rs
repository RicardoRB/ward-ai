//! The members of a Turborepo root that hold another language's build file. Each one is checked as
//! its own project, and its results name it by its path below the repository root.

use crate::domain::finding::{Finding, GateFindings};
use crate::domain::gate::{CheckReport, GateResult};
use crate::domain::paths;
use std::path::{Path, PathBuf};

/// Whether `path` lies in `directory`, comparing normalized absolute paths.
pub(super) fn inside(path: &Path, directory: &Path) -> bool {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    paths::normalize(&absolute).starts_with(directory)
}

/// Whether `path` lies in one of `directories`.
pub(super) fn inside_any(path: &Path, directories: &[PathBuf]) -> bool {
    directories.iter().any(|directory| inside(path, directory))
}

/// Whether the root's report and the member reports so far all passed.
pub(super) fn passed(own: &CheckReport, nested: &[CheckReport]) -> bool {
    own.passed() && nested.iter().all(CheckReport::passed)
}

/// `own` with each nested report's results appended, named by its project path.
pub(super) fn merge(own: CheckReport, nested: Vec<CheckReport>) -> CheckReport {
    let root = own.project.root.clone();
    let mut results = own.results;
    for report in nested {
        let label = label(&root, &report.project.root);
        results.extend(report.results.into_iter().map(|result| named(result, &label)));
    }
    CheckReport { results, ..own }
}

fn named(result: GateResult, label: &str) -> GateResult {
    let findings = GateFindings::of(result.findings.items().iter().map(|finding| rebased(finding, label)).collect()).with_limit(result.findings.limit());
    GateResult { name: format!("{label}: {}", result.name), findings, ..result }
}

pub(super) fn rebased(finding: &Finding, label: &str) -> Finding {
    match &finding.file {
        Some(file) if !Path::new(file).is_absolute() => Finding {
            file: Some(format!("{label}/{file}")),
            path: Vec::new(),
            flow_confidence: None,
            assumptions: Vec::new(),
            ..finding.clone()
        },
        _ => finding.clone(),
    }
}

fn label(root: &Path, member: &Path) -> String {
    member.strip_prefix(root).unwrap_or(member).to_string_lossy().replace('\\', "/")
}
