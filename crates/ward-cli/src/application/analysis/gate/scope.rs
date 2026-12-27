//! Which findings the check reports: `--scope production`, the rules' own exclude paths, the edited
//! files of `--focus` and the findings a project comment suppresses.
use super::AnalysisGate;
use crate::application::analysis::suppressed;
use crate::domain::partial::Focus;
use ward_analysis_api::domain::ir::{AnalysisFinding, SourceUnit};
use ward_analysis_engine::application::selection::RuleSet;
use ward_analysis_engine::domain::check::Sources;
use ward_analysis_engine::domain::rule::RuleRunResult;
use std::collections::BTreeSet;

impl AnalysisGate {
    /// With `--scope production`, the findings in test files are left out.
    pub(super) fn in_scope(&self, findings: Vec<AnalysisFinding>) -> Vec<AnalysisFinding> {
        if !self.settings.production_only {
            return findings;
        }
        findings.into_iter().filter(|finding| !finding.file().is_some_and(|file| Sources::Test.admits(file))).collect()
    }

    /// The run without the findings that a reviewed comment of the project suppresses, unless the
    /// check says `honor-suppressions = false`.
    pub(super) fn honoring(&self, run: RuleRunResult, units: &[SourceUnit]) -> (RuleRunResult, Vec<suppressed::Suppressed>) {
        if !self.settings.honor_suppressions {
            return (run, Vec::new());
        }
        let (kept, suppressed) = suppressed::split(run.findings().to_vec(), units);
        (RuleRunResult::new(kept, run.execution_errors().to_vec(), run.not_run().to_vec()), suppressed)
    }

    /// With a focus, keeps the findings in its files. Execution errors and rules that did not run
    /// stay, so unanalysed code is never a pass: the run after an edit still fails for a file that
    /// was not edited and cannot be parsed. Only a rule that fails on such a file waits for the full
    /// check.
    pub(super) fn focused(&self, findings: Vec<AnalysisFinding>) -> Vec<AnalysisFinding> {
        if self.focus == Focus::Project {
            return findings;
        }
        let paths: BTreeSet<&str> = self.focus.paths().iter().map(String::as_str).collect();
        findings.into_iter().filter(|finding| finding.file().is_some_and(|file| paths.contains(file))).collect()
    }
}

pub(super) fn excluded(findings: Vec<AnalysisFinding>, set: &RuleSet) -> Vec<AnalysisFinding> {
    if set.exclude_paths().is_empty() {
        return findings;
    }
    let leaves_out = |finding: &AnalysisFinding| {
        finding.file().is_some_and(|file| {
            set.exclude_paths().iter().any(|(rule, patterns)| rule == finding.rule_id() && patterns.iter().any(|pattern| pattern.is_whole_match(file)))
        })
    };
    findings.into_iter().filter(|finding| !leaves_out(finding)).collect()
}
