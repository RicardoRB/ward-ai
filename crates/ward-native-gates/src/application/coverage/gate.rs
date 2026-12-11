//! The `coverage` gate: the line (and branch) coverage of the reports against the minimums.

use super::ports::{CoverageFiles, SourceListing};
use super::reports::{ReportSearch, TESTS_FIRST};
use crate::domain::coverage::{CoverageMatching, LineCoverage, LineHits};
use crate::domain::gate::{GateOutcome, Status};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct CoverageSettings {
    pub minimum: u64,
    pub minimum_branches: Option<u64>,
    /// The `report` paths of the check; empty means the conventional report.
    pub reports: Vec<String>,
    pub conventional: Result<String, String>,
}

pub struct CoverageGate<'a> {
    pub name: String,
    pub settings: CoverageSettings,
    pub files: &'a dyn CoverageFiles,
    pub sources: &'a dyn SourceListing,
}

fn describe(kind: &str, coverage: LineCoverage, limit: u64, below: bool) -> String {
    format!("{kind} coverage {}% {} the minimum of {limit}%.", coverage.percent(), if below { "is below" } else { "meets" })
}

fn totals(files: &dyn CoverageFiles, root: &Path, hits: &[LineHits]) -> (LineCoverage, LineCoverage) {
    let modules = files.module_directories(root);
    let mut merged: std::collections::BTreeMap<String, crate::domain::coverage::FileLines> = std::collections::BTreeMap::new();
    for report in hits {
        let module = module_of(&modules, &report.report);
        for entry in &report.entries {
            let key = format!("{module}|{}", entry.name);
            let lines = merged.get(&key).map_or_else(|| entry.lines.clone(), |known| known.merge(&entry.lines));
            merged.insert(key, lines);
        }
    }
    let sum = |count: fn(&crate::domain::coverage::FileLines) -> (u64, u64)| merged.values().map(count).fold((0, 0), |(a, b), (c, d)| (a + c, b + d));
    let lines = sum(|file| (file.covered.len() as u64, file.coverable.len() as u64));
    let branches = sum(|file| (file.covered_branch_count(), file.branch_count()));
    (LineCoverage { covered: lines.0, executable: lines.1 }, LineCoverage { covered: branches.0, executable: branches.1 })
}

/// The deepest module folder that holds the report.
fn module_of(modules: &[PathBuf], report: &Path) -> String {
    let file = crate::domain::path::normalize_slashes(report);
    let best = modules.iter().map(|module| crate::domain::path::normalize_slashes(module)).filter(|module| file.starts_with(&format!("{}/", module.trim_end_matches('/')))).max_by_key(|module| module.matches('/').count());
    best.unwrap_or_default()
}

impl CoverageGate<'_> {
    /// `started` is when the check's command began, when it has one: only reports written since
    /// then count. Without a command the reports must be newer than the sources they name.
    pub fn execute(&self, root: &Path, started: Option<SystemTime>) -> GateOutcome {
        match self.check(root, started) {
            Ok(outcome) => outcome,
            Err(message) => {
                log::info!("event=coverage-unusable gate={}", self.name);
                GateOutcome::execution_error(&self.name, &message)
            }
        }
    }

    fn check(&self, root: &Path, started: Option<SystemTime>) -> Result<GateOutcome, String> {
        let search = ReportSearch { root, paths: &self.settings.reports, conventional: self.settings.conventional.as_ref().map(String::as_str).map_err(String::as_str), first: TESTS_FIRST };
        let located = search.locate(self.files)?;
        let reports = match started {
            Some(since) => self.written_since(&located, since)?,
            None => located,
        };
        let hits = search.parse(self.files, &reports)?;
        if started.is_none() {
            let sources: BTreeSet<String> = self.sources.sources(root).into_iter().map(|file| file.path).collect();
            search.require_fresh(self.files, &CoverageMatching::of(root, &hits, &sources).named_by)?;
        }
        let (lines, branches) = totals(self.files, root, &hits);
        if lines.executable == 0 {
            return Err(format!("The coverage reports have no coverable line.{TESTS_FIRST}"));
        }
        if self.settings.minimum_branches.is_some() && hits.iter().all(|hit| !hit.records_branches) {
            return Err("The coverage reports record no branches, so the branch minimum cannot be checked. The tool did not measure branches; enable branch coverage in it. coverage.py also writes no branch record for code that has no branch.".to_owned());
        }
        log::info!("event=coverage-totals gate={} lines={}/{} branches={}/{}", self.name, lines.covered, lines.executable, branches.covered, branches.executable);
        Ok(self.compare(lines, branches))
    }

    fn written_since(&self, files: &[PathBuf], started: SystemTime) -> Result<Vec<PathBuf>, String> {
        let fresh: Vec<PathBuf> = files.iter().filter(|file| self.files.modified(file) >= started).cloned().collect();
        if fresh.is_empty() {
            return Err("No coverage report was written after the command started; the reports that exist are left from an earlier run.".to_owned());
        }
        Ok(fresh)
    }

    fn compare(&self, lines: LineCoverage, branches: LineCoverage) -> GateOutcome {
        let lines_below = lines.below(self.settings.minimum);
        let branches_below = self.settings.minimum_branches.is_some_and(|limit| branches.below(limit));
        let mut summary = describe("Line", lines, self.settings.minimum, lines_below);
        if let Some(limit) = self.settings.minimum_branches {
            summary = format!("{summary} {}", describe("Branch", branches, limit, branches_below));
        }
        let status = if lines_below || branches_below { Status::Failed } else { Status::Passed };
        GateOutcome { name: self.name.clone(), status, summary, errors: 0, warnings: 0, findings: Vec::new(), stderr: String::new(), suppressed: Vec::new() }
    }
}
