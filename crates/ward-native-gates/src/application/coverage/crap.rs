//! The `crap` gate: change risk anti-patterns, from the complexity of each function and its coverage.

use super::ports::{CoverageFiles, FunctionMeasures, SourceFile, SourceListing};
use super::reports::{ReportSearch, CRAP_FIRST};
use crate::domain::coverage::{CoverageMatching, CrapScore, FileLines, Function};
use crate::domain::gate::{Finding, GateOutcome, Severity, Status};
use std::collections::BTreeSet;
use std::path::Path;

pub struct CrapSettings {
    pub max: u32,
    pub reports: Vec<String>,
    pub conventional: Result<String, String>,
}

pub struct CrapGate<'a> {
    pub name: String,
    pub settings: CrapSettings,
    pub files: &'a dyn CoverageFiles,
    pub sources: &'a dyn SourceListing,
    pub measures: &'a dyn FunctionMeasures,
}

/// Coverage of each function: the coverable lines go to the innermost function that holds them.
fn score(functions: &[Function], lines: Option<&FileLines>) -> Vec<CrapScore> {
    let mut coverable = vec![0_u32; functions.len()];
    let mut covered = vec![0_u32; functions.len()];
    for line in lines.iter().flat_map(|file| file.coverable.iter()) {
        let owner = functions.iter().enumerate().filter(|(_, function)| function.start_line <= *line && *line <= function.end_line).min_by_key(|(_, function)| function.end_line - function.start_line);
        if let (Some((index, _)), Some(file)) = (owner, lines) {
            coverable[index] += 1;
            covered[index] += u32::from(file.covered.contains(line));
        }
    }
    functions.iter().enumerate().map(|(index, function)| CrapScore::of(function.complexity, (coverable[index] > 0).then(|| f64::from(covered[index]) / f64::from(coverable[index])))).collect()
}

impl CrapGate<'_> {
    pub fn execute(&self, root: &Path) -> GateOutcome {
        match self.run(root) {
            Ok(outcome) => outcome,
            Err(message) => {
                log::info!("event=crap-unusable gate={}", self.name);
                GateOutcome::execution_error(&self.name, &message)
            }
        }
    }

    fn run(&self, root: &Path) -> Result<GateOutcome, String> {
        let search = ReportSearch { root, paths: &self.settings.reports, conventional: self.settings.conventional.as_ref().map(String::as_str).map_err(String::as_str), first: CRAP_FIRST };
        let hits = search.parse(self.files, &search.locate(self.files)?)?;
        let units = self.in_members(root, self.sources.sources(root));
        let paths: BTreeSet<String> = units.iter().map(|unit| unit.path.clone()).collect();
        let matching = CoverageMatching::of(root, &hits, &paths);
        if matching.lines.is_empty() {
            return Err("The coverage reports name no project source file. The coverage check must run first.".to_owned());
        }
        search.require_fresh(self.files, &matching.named_by)?;
        let mut findings = Vec::new();
        let mut scored = 0;
        for unit in &units {
            let functions = self.functions(unit, matching.lines.contains_key(&unit.path))?;
            let scores = score(&functions, matching.lines.get(&unit.path));
            scored += scores.len();
            findings.extend(functions.iter().zip(&scores).filter(|(_, score)| score.score > f64::from(self.settings.max)).map(|(function, score)| self.finding(unit, function, score)));
        }
        findings.sort_by(|left, right| (&left.file, left.line, left.column).cmp(&(&right.file, right.line, right.column)));
        Ok(self.result(findings, scored))
    }

    /// The files inside the declared members: a file the report does not name still counts, one
    /// outside every member (a fixture, a spike) does not.
    fn in_members(&self, root: &Path, units: Vec<SourceFile>) -> Vec<SourceFile> {
        let Some(members) = self.sources.members(root) else { return units };
        log::debug!("event=crap-members gate={} members={}", self.name, members.len());
        units.into_iter().filter(|unit| members.iter().any(|member| root.join(&unit.path).starts_with(member))).collect()
    }

    fn functions(&self, unit: &SourceFile, named: bool) -> Result<Vec<Function>, String> {
        match self.measures.functions(unit) {
            Ok(Some(functions)) => Ok(functions),
            Ok(None) => Ok(Vec::new()),
            Err(_) if named => Err(format!("{} is named by a coverage report but cannot be parsed.", unit.path)),
            Err(_) => Ok(Vec::new()),
        }
    }

    fn finding(&self, unit: &SourceFile, function: &Function, score: &CrapScore) -> Finding {
        let message = format!("CRAP score {} is above {} (complexity {}, coverage {})", score.display(), self.settings.max, score.complexity, score.coverage_display());
        Finding { gate: self.name.clone(), tool: "ward".to_owned(), rule: "crap".to_owned(), severity: Severity::Error, message, file: Some(unit.path.clone()), line: Some(function.start_line), column: Some(function.start_column) }
    }

    fn result(&self, findings: Vec<Finding>, scored: usize) -> GateOutcome {
        log::info!("event=crap-scored gate={} functions={scored} above={} max={}", self.name, findings.len(), self.settings.max);
        GateOutcome {
            name: self.name.clone(),
            status: if findings.is_empty() { Status::Passed } else { Status::Failed },
            summary: format!("{scored} function(s) scored, {} above {}", findings.len(), self.settings.max),
            errors: findings.len(),
            warnings: 0,
            findings,
            stderr: String::new(),
            suppressed: Vec::new(),
        }
    }
}
