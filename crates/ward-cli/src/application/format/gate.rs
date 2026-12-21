//! The `ward-format` gate: one error per file that the native formatter would change, at its first
//! differing line. A file the formatter refuses, or that cannot be read, is an execution error,
//! never a pass.

use super::evaluator::NOT_FORMATTED;
use super::outcome::{FormatFileOutcome, Verdict};
use super::service::FormatService;
use crate::domain::finding::{Finding, FindingSeverity, GateFindings};
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::project::Project;
use std::rc::Rc;

/// The rule id of every finding.
const RULE: &str = "ward-format";
const TOOL: &str = "ward";

pub struct FormatGate {
    name: String,
    service: Rc<FormatService>,
    focus: Vec<String>,
}

impl FormatGate {
    /// The gate checks only the root-relative paths of `focus`, or every file when it is empty.
    pub fn new(name: &str, service: Rc<FormatService>, focus: &[String]) -> FormatGate {
        FormatGate { name: name.to_owned(), service, focus: focus.to_vec() }
    }

    fn result(&self, outcomes: &[FormatFileOutcome]) -> GateResult {
        let findings: Vec<Finding> = outcomes.iter().filter(|o| o.verdict == Verdict::NeedsFormatting).map(finding).collect();
        let broken: Vec<&FormatFileOutcome> = outcomes.iter().filter(|o| o.verdict.is_broken()).collect();
        let status = match (broken.is_empty(), findings.is_empty()) {
            (false, _) => GateStatus::ExecutionError,
            (true, true) => GateStatus::Passed,
            (true, false) => GateStatus::Failed,
        };
        GateResult {
            summary: Some(summary(findings.len(), broken.len())),
            stderr: broken.iter().map(|o| format!("{}: {}", o.path, o.reason)).collect::<Vec<_>>().join("\n"),
            errors: Some(u32::try_from(findings.len()).unwrap_or(u32::MAX)),
            warnings: Some(0),
            findings: GateFindings::of(findings),
            ..GateResult::new(&self.name, status)
        }
    }
}

impl QualityGate for FormatGate {
    fn name(&self) -> &str {
        &self.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        match self.service.check(&project.root, &self.focus) {
            Ok(outcomes) => self.result(&outcomes),
            Err(error) => GateResult {
                summary: Some("format configuration error".to_owned()),
                stderr: error.0,
                errors: Some(0),
                warnings: Some(0),
                ..GateResult::new(&self.name, GateStatus::ExecutionError)
            },
        }
    }
}

fn finding(outcome: &FormatFileOutcome) -> Finding {
    Finding {
        tool: TOOL.to_owned(),
        rule_id: RULE.to_owned(),
        severity: FindingSeverity::Error,
        message: NOT_FORMATTED.to_owned(),
        file: Some(outcome.path.clone()),
        line: u32::try_from(outcome.line).ok().filter(|line| *line > 0),
        column: None,
        help_uri: None,
        path: Vec::new(),
        flow_confidence: None, certainty: crate::domain::finding::Certainty::High, test_code: false,
        assumptions: Vec::new(),
    }
}

fn summary(unformatted: usize, broken: usize) -> String {
    if broken > 0 {
        format!("{broken} file(s) could not be formatted")
    } else if unformatted == 0 {
        "all files formatted".to_owned()
    } else {
        format!("{unformatted} file(s) not formatted")
    }
}
