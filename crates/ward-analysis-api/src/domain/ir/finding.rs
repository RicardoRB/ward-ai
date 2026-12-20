//! Findings, their severity and the one order they are reported in.

use super::span::Span;
use crate::domain::error::InvalidArgument;
use std::cmp::Ordering;

/// The language of a source unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AnalysisLanguage {
    /// Java.
    Java,
    /// Kotlin.
    Kotlin,
    /// TypeScript.
    TypeScript,
    /// JavaScript.
    JavaScript,
    /// Python.
    Python,
    /// Swift.
    Swift,
    /// Rust.
    Rust,
    /// C#.
    CSharp,
    /// OpenAPI documents.
    OpenApi,
    /// Android resources.
    Android,
}

/// How serious a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AnalysisSeverity {
    /// Fails the check.
    Error,
    /// Worth fixing.
    Warning,
    /// For information.
    Note,
}

/// How sure a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Confidence {
    /// The flow was shown to exist.
    Proven,
    /// The flow may exist.
    Possible,
}

impl Confidence {
    const ALL: [Self; 2] = [Self::Proven, Self::Possible];

    /// The lowercase name used in reports.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Proven => "proven",
            Self::Possible => "possible",
        }
    }

    /// The confidence a report key names.
    #[must_use]
    pub fn by_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|confidence| confidence.key() == key)
    }
}

/// How sure Ward is that a finding is right, apart from how much the problem matters. A rule reports
/// `Low` when it cannot decide, for example when a type is unknown or a symbol does not resolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Certainty {
    /// Ward is sure.
    #[default]
    High,
    /// Ward guessed; the finding never fails a gate.
    Low,
}

impl Certainty {
    const ALL: [Self; 2] = [Self::High, Self::Low];

    /// The lowercase name used in reports.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Low => "low",
        }
    }

    /// The certainty a report key names.
    #[must_use]
    pub fn by_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|certainty| certainty.key() == key)
    }
}

/// One step of the path that leads to a finding.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FlowStep {
    /// Where the step is.
    pub span: Span,
    /// What happens there.
    pub message: String,
    /// The file of the step, when it is not the file of the finding.
    pub file: Option<String>,
}

/// A problem a rule found.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AnalysisFinding {
    rule_id: String,
    severity: AnalysisSeverity,
    message: String,
    file: Option<String>,
    line: Option<usize>,
    column: Option<usize>,
    help_uri: Option<String>,
    path: Vec<FlowStep>,
    confidence: Option<Confidence>,
    assumptions: Vec<String>,
    certainty: Certainty,
    target_needed: u32,
    test_code: bool,
}

/// The parts of a finding that are not its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindingDetail {
    /// The rule id.
    pub rule_id: String,
    /// How serious it is.
    pub severity: AnalysisSeverity,
    /// What is wrong.
    pub message: String,
}

impl AnalysisFinding {
    /// A finding at an optional place, or the rule it breaks.
    ///
    /// # Errors
    /// Fails when a line or column is below 1.
    pub fn new(
        detail: FindingDetail,
        file: Option<String>,
        position: Option<(usize, usize)>,
    ) -> Result<Self, InvalidArgument> {
        if position.is_some_and(|(line, column)| line < 1 || column < 1) {
            return Err(InvalidArgument::new("line and column are 1-based"));
        }
        Ok(Self {
            rule_id: detail.rule_id,
            severity: detail.severity,
            message: detail.message,
            file,
            line: position.map(|(line, _)| line),
            column: position.map(|(_, column)| column),
            help_uri: None,
            path: Vec::new(),
            confidence: None,
            assumptions: Vec::new(),
            certainty: Certainty::High,
            target_needed: 0,
            test_code: false,
        })
    }

    /// The same finding with the given certainty.
    #[must_use]
    pub const fn with_certainty(mut self, certainty: Certainty) -> Self {
        self.certainty = certainty;
        self
    }

    /// The same finding, reported only when the target language version of its project is at
    /// least `version` (encoded as `major * 100 + minor`); 0 asks for nothing. A check that finds
    /// a version-dependent fact names there the version the fact needs.
    #[must_use]
    pub const fn with_target_needed(mut self, version: u32) -> Self {
        self.target_needed = version;
        self
    }

    /// The same finding, marked as lying in test code (or not): code that its language does not
    /// ship, so a report gives it the `test` scope whatever its path.
    #[must_use]
    pub const fn with_test_code(mut self, test_code: bool) -> Self {
        self.test_code = test_code;
        self
    }

    /// The same finding with a help link.
    #[must_use]
    pub fn with_help_uri(mut self, uri: impl Into<String>) -> Self {
        self.help_uri = Some(uri.into());
        self
    }

    /// The same finding with the path that leads to it, its confidence and its assumptions.
    #[must_use]
    pub fn with_flow(
        mut self,
        path: Vec<FlowStep>,
        confidence: Option<Confidence>,
        assumptions: Vec<String>,
    ) -> Self {
        self.path = path;
        self.confidence = confidence;
        self.assumptions = assumptions;
        self
    }

    /// The rule id.
    #[must_use]
    pub fn rule_id(&self) -> &str {
        &self.rule_id
    }

    /// How serious it is.
    #[must_use]
    pub const fn severity(&self) -> AnalysisSeverity {
        self.severity
    }

    /// What is wrong.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The file, when the finding has one.
    #[must_use]
    pub fn file(&self) -> Option<&str> {
        self.file.as_deref()
    }

    /// The 1-based line.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        self.line
    }

    /// The 1-based column.
    #[must_use]
    pub const fn column(&self) -> Option<usize> {
        self.column
    }

    /// The help link.
    #[must_use]
    pub fn help_uri(&self) -> Option<&str> {
        self.help_uri.as_deref()
    }

    /// The steps that lead to the finding.
    #[must_use]
    pub fn path(&self) -> &[FlowStep] {
        &self.path
    }

    /// How sure the finding is.
    #[must_use]
    pub const fn confidence(&self) -> Option<Confidence> {
        self.confidence
    }

    /// How sure Ward is of the finding; a `Low` one never fails a gate.
    #[must_use]
    pub const fn certainty(&self) -> Certainty {
        self.certainty
    }

    /// The lowest target version of its project at which the finding holds, or 0.
    #[must_use]
    pub const fn target_needed(&self) -> u32 {
        self.target_needed
    }

    /// Whether the finding lies in test code that the source itself declares.
    #[must_use]
    pub const fn is_test_code(&self) -> bool {
        self.test_code
    }

    /// What the finding takes for granted.
    #[must_use]
    pub fn assumptions(&self) -> &[String] {
        &self.assumptions
    }
}

/// Strings compare as Java compares them, by UTF-16 code unit, which differs from the byte order
/// of `str` for a character outside the Basic Multilingual Plane against U+E000 to U+FFFF.
fn utf16(left: &str, right: &str) -> Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

fn utf16_option(left: Option<&str>, right: Option<&str>) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) => utf16(left, right),
        _ => left.is_some().cmp(&right.is_some()),
    }
}

/// The order of reports: file, line, column, rule id, message; a missing file, line or column
/// sorts first. This is `AnalysisFindingOrder.ORDER`.
#[must_use]
pub fn finding_order(left: &AnalysisFinding, right: &AnalysisFinding) -> Ordering {
    utf16_option(left.file(), right.file())
        .then_with(|| left.line.cmp(&right.line))
        .then_with(|| left.column.cmp(&right.column))
        .then_with(|| utf16(&left.rule_id, &right.rule_id))
        .then_with(|| utf16(&left.message, &right.message))
}

fn same_place(kept: &AnalysisFinding, next: &AnalysisFinding) -> bool {
    next.line.is_some()
        && next.column.is_some()
        && kept.rule_id == next.rule_id
        && kept.file == next.file
        && kept.line == next.line
        && kept.column == next.column
        && kept.message == next.message
}

/// The findings in report order, with one finding left for each rule, place and message. A finding
/// without a line and column is never dropped.
#[must_use]
pub fn sorted_distinct(findings: &[AnalysisFinding]) -> Vec<AnalysisFinding> {
    let mut sorted = findings.to_vec();
    sorted.sort_by(finding_order);
    let mut kept: Vec<AnalysisFinding> = Vec::with_capacity(sorted.len());
    for finding in sorted {
        if kept.last().is_none_or(|last| !same_place(last, &finding)) {
            kept.push(finding);
        }
    }
    kept
}
