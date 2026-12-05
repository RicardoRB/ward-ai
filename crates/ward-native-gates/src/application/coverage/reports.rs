//! Finds and reads the coverage reports of a project.

use super::ports::CoverageFiles;
use crate::domain::coverage::LineHits;
use crate::domain::path::normalize_slashes;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const CRAP_FIRST: &str = " The coverage check must run first, so that it writes the report.";
pub const TESTS_FIRST: &str = " Run the test gate first, so that the tests write the report.";

/// Where to look: configured paths, or the conventional report of the build tool.
pub struct ReportSearch<'a> {
    pub root: &'a Path,
    pub paths: &'a [String],
    /// The conventional report path of the build tool, or the tool's display name when it has none.
    pub conventional: Result<&'a str, &'a str>,
    pub first: &'a str,
}

fn display(root: &Path, report: &Path) -> String {
    let (base, normal) = (normalize_slashes(root), normalize_slashes(report));
    normal.strip_prefix(&format!("{}/", base.trim_end_matches('/'))).map_or(normal.clone(), str::to_owned)
}

impl ReportSearch<'_> {
    pub fn locate(&self, files: &dyn CoverageFiles) -> Result<Vec<PathBuf>, String> {
        if self.paths.is_empty() {
            return self.conventional_reports(files);
        }
        let mut found = Vec::new();
        for path in self.paths {
            found.extend(self.configured(files, path)?);
        }
        Ok(found)
    }

    fn conventional_reports(&self, files: &dyn CoverageFiles) -> Result<Vec<PathBuf>, String> {
        let conventional = match self.conventional {
            Ok(path) => path,
            Err(tool) => return Err(format!("{tool} has no conventional coverage report location; set 'report'.")),
        };
        let found: Vec<PathBuf> = files.module_directories(self.root).iter().map(|directory| directory.join(conventional)).filter(|path| files.is_file(path)).collect();
        if found.is_empty() {
            return Err(format!("No coverage report {conventional} was found.{}", self.first));
        }
        Ok(found)
    }

    fn configured(&self, files: &dyn CoverageFiles, path: &str) -> Result<Vec<PathBuf>, String> {
        if path.contains('*') {
            let matched = files.matching(self.root, path);
            return if matched.is_empty() { Err(format!("No coverage report matches {path}.{}", self.first)) } else { Ok(matched) };
        }
        let report = self.root.join(path);
        if files.is_file(&report) { Ok(vec![report]) } else { Err(format!("The coverage report {path} does not exist.{}", self.first)) }
    }

    pub fn parse(&self, files: &dyn CoverageFiles, reports: &[PathBuf]) -> Result<Vec<LineHits>, String> {
        reports
            .iter()
            .map(|report| {
                files.read(report).map_err(|_| format!("{} cannot be parsed as a JaCoCo XML or lcov report; no score was used.{}", display(self.root, report), self.first))
            })
            .collect()
    }

    /// A report older than a source file it names is stale.
    pub fn require_fresh(&self, files: &dyn CoverageFiles, named_by: &BTreeMap<String, BTreeSet<PathBuf>>) -> Result<(), String> {
        for (source, reports) in named_by {
            let changed = files.modified(&self.root.join(source));
            if let Some(stale) = reports.iter().find(|report| changed > files.modified(report)) {
                return Err(format!("{} is older than {source}, which it names.{}", display(self.root, stale), self.first));
            }
        }
        Ok(())
    }
}
