//! Gathers the outcomes of one run and returns them in the stable order.
use super::trees::unparsed_error;
use crate::domain::rule::{RuleExecutionError, RuleNotRun, RuleRunResult};
use ward_analysis_api::domain::ir::{AnalysisFinding, sorted_distinct};

/// What one unit or one run produced so far. Not shared between threads: each unit has its own.
#[derive(Debug, Clone, Default)]
pub struct RuleRunCollector {
    pub(super) findings: Vec<AnalysisFinding>,
    pub(super) errors: Vec<RuleExecutionError>,
    pub(super) not_run: Vec<RuleNotRun>,
    /// Whether a frontend panicked while this was made, so it is not kept for another run.
    pub(super) panicked: bool,
}

impl RuleRunCollector {
    pub(super) fn finding(&mut self, finding: AnalysisFinding) {
        self.findings.push(finding);
    }

    pub(super) fn record_error(&mut self, error: RuleExecutionError) {
        self.errors.push(error);
    }

    pub(super) fn not_run(&mut self, skipped: RuleNotRun) {
        self.not_run.push(skipped);
    }

    /// Adds everything `other` gathered, after what this collector holds.
    pub(super) fn add_all(&mut self, other: Self) {
        self.findings.extend(other.findings);
        self.errors.extend(other.errors);
        self.not_run.extend(other.not_run);
        self.panicked |= other.panicked;
    }

    /// Records the files at `paths`, whose frontend panicked when other files read them, unless the
    /// run of their own rules has already: they were left out of what those files were read with.
    pub(super) fn unread(&mut self, paths: &[String]) {
        for path in paths {
            let error = unparsed_error(path);
            if !self.errors.contains(&error) {
                self.record_error(error);
            }
        }
    }

    /// The result: findings sorted and distinct, errors by path, rule and reason, skipped rules by id.
    pub(super) fn result(self) -> RuleRunResult {
        let mut errors = self.errors;
        errors.sort_by(|a, b| {
            (&a.path, &a.rule_id, &a.reason).cmp(&(&b.path, &b.rule_id, &b.reason))
        });
        let mut not_run = self.not_run;
        not_run.sort_by(|a, b| a.rule_id.cmp(&b.rule_id));
        RuleRunResult::new(sorted_distinct(&self.findings), errors, not_run)
    }
}
