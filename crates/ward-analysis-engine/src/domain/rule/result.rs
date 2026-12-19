//! What a rule match and a run produce.
use super::RuleCapability;
use ward_analysis_api::domain::ir::{AnalysisFinding, Certainty, Confidence, FlowStep, Span};

/// One place where a rule matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleMatch {
    /// Where the match is, or none when the rule reports no position.
    pub span: Option<Span>,
    /// The message of the finding.
    pub message: String,
    /// The steps of the path of the match, in order.
    pub path: Vec<FlowStep>,
    /// How sure a data-flow match is.
    pub confidence: Option<Confidence>,
    /// The steps of the flow that were assumed, not proved.
    pub assumptions: Vec<String>,
    /// How sure the rule is; `Low` when it cannot decide, such as an unknown type.
    pub certainty: Certainty,
    /// The lowest target version of the project at which the match holds, or 0 (see `AnalysisFinding::with_target_needed`).
    pub target_needed: u32,
}

impl RuleMatch {
    /// A match at `span` without a path.
    #[must_use]
    pub fn at(span: Span, message: impl Into<String>) -> Self {
        Self {
            span: Some(span),
            message: message.into(),
            path: Vec::new(),
            confidence: None,
            assumptions: Vec::new(),
            certainty: Certainty::High,
            target_needed: 0,
        }
    }

    /// The same match, reported with `certainty`.
    #[must_use]
    pub fn with_certainty(self, certainty: Certainty) -> Self {
        Self { certainty, ..self }
    }

    /// The same match, holding only from the target `version` of the project on.
    #[must_use]
    pub fn with_target_needed(self, target_needed: u32) -> Self {
        Self { target_needed, ..self }
    }
}

/// A match of a whole-project rule: the file it is in and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMatch {
    /// The project-relative path of the file.
    pub path: String,
    /// Where the match is, or none for the file as a whole.
    pub span: Option<Span>,
    /// The message of the finding.
    pub message: String,
}

/// A unit or rule that could not be analysed. It is an error, never a finding or a pass.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RuleExecutionError {
    /// The rule that failed, or none when a unit failed for every rule.
    pub rule_id: Option<String>,
    /// The path of the unit, or none when a rule failed before any unit.
    pub path: Option<String>,
    /// A short description with no source text.
    pub reason: String,
}

/// A rule that was not run because its frontend lacks a capability.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RuleNotRun {
    /// The rule id.
    pub rule_id: String,
    /// The capability the frontend does not provide.
    pub missing: RuleCapability,
}

/// Everything one engine run produced, each list in the engine's stable order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RuleRunResult {
    findings: Vec<AnalysisFinding>,
    execution_errors: Vec<RuleExecutionError>,
    not_run: Vec<RuleNotRun>,
}

impl RuleRunResult {
    /// A result of the three lists.
    #[must_use]
    pub const fn new(
        findings: Vec<AnalysisFinding>,
        execution_errors: Vec<RuleExecutionError>,
        not_run: Vec<RuleNotRun>,
    ) -> Self {
        Self {
            findings,
            execution_errors,
            not_run,
        }
    }

    /// The findings, sorted by file, line, column, rule id and message.
    #[must_use]
    pub fn findings(&self) -> &[AnalysisFinding] {
        &self.findings
    }

    /// The units and rules that could not be analysed.
    #[must_use]
    pub fn execution_errors(&self) -> &[RuleExecutionError] {
        &self.execution_errors
    }

    /// The rules skipped for a missing capability.
    #[must_use]
    pub fn not_run(&self) -> &[RuleNotRun] {
        &self.not_run
    }
}
