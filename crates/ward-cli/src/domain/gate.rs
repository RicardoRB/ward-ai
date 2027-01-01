//! Gates and their results: what a check run reports.

use crate::domain::finding::{GateFindings, GateSection, RuleCount, SeverityThreshold, SuppressedFinding, Visible};
use crate::domain::project::Project;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateStatus {
    Passed,
    Failed,
    Skipped,
    Unavailable,
    ExecutionError,
}

impl GateStatus {
    /// The upper-case name the JSON report uses.
    pub fn name(self) -> &'static str {
        match self {
            GateStatus::Passed => "PASSED",
            GateStatus::Failed => "FAILED",
            GateStatus::Skipped => "SKIPPED",
            GateStatus::Unavailable => "UNAVAILABLE",
            GateStatus::ExecutionError => "EXECUTION_ERROR",
        }
    }
}

/// How a partial check ran a gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateScope {
    Skipped,
    Narrowed,
    Full,
}

impl GateScope {
    pub fn label(self) -> &'static str {
        match self {
            GateScope::Skipped => "skipped",
            GateScope::Narrowed => "narrowed",
            GateScope::Full => "full",
        }
    }
}

/// Why a gate could not run in this environment: its executable is missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prerequisite {
    pub executable: String,
    pub remediation: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateResult {
    pub name: String,
    pub gate_type: String,
    pub status: GateStatus,
    pub command: Vec<String>,
    pub exit_code: i32,
    pub duration: Duration,
    pub stdout: String,
    pub stderr: String,
    pub summary: Option<String>,
    pub scope: Option<GateScope>,
    pub prerequisite: Option<Prerequisite>,
    /// Error and warning findings, for a gate that counts them; `None` for one that does not.
    pub errors: Option<u32>,
    pub warnings: Option<u32>,
    pub findings: GateFindings,
    pub sections: Vec<GateSection>,
    /// The findings of high certainty per rule, most first; empty for a gate that has no rules.
    pub rules: Vec<RuleCount>,
    /// The files the gate left out without analysing them, such as minified scripts.
    pub skipped_files: Vec<SkippedFile>,
    /// The files the gate analysed and read from its cache, for a gate that counts them.
    pub files: Option<FileCounts>,
    /// The findings the project suppressed itself, which never fail the gate.
    pub suppressed: Vec<SuppressedFinding>,
    /// How many rules over the whole project a check after an edit left to the full check.
    pub project_rules_not_run: usize,
}

/// How many files a run analysed and how many it took from the cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileCounts {
    pub analysed: usize,
    pub from_cache: usize,
}

impl FileCounts {
    /// What the run did with its files, for the summary of a report: `12 file(s) analysed, 30 read
    /// from the cache, 3 skipped (2 minified, 1 over the size limit)`.
    pub fn describe(&self, skipped: &[SkippedFile]) -> String {
        let mut text = format!("{} file(s) analysed, {} read from the cache", self.analysed, self.from_cache);
        if !skipped.is_empty() {
            text.push_str(&format!(", {} skipped ({})", skipped.len(), why_skipped(skipped)));
        }
        text
    }
}

/// The reasons files were left out, each with its count: `2 minified, 1 over the size limit`.
fn why_skipped(skipped: &[SkippedFile]) -> String {
    let count = |reason: &str| skipped.iter().filter(|file| file.reason == reason).count();
    let reasons = [
        (count(crate::domain::minified::MINIFIED), "minified"),
        (count(crate::domain::minified::VENDORED), "vendored"),
        (count(crate::domain::minified::EXCLUDED), "excluded"),
        (count(crate::domain::oversize::TOO_LARGE), "over the size limit"),
        (count(crate::domain::oversize::TOO_COMPLEX), "over the work limit"),
    ];
    reasons.iter().filter(|(count, _)| *count > 0).map(|(count, what)| format!("{count} {what}")).collect::<Vec<_>>().join(", ")
}

/// A file a gate left out, with the reason the reports give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedFile {
    pub path: String,
    pub reason: &'static str,
    /// The size of a file left out for its size, in bytes.
    pub bytes: Option<u64>,
    /// The limit of syntax nodes a file went over when it was left out for its work (`too-complex`).
    pub nodes_limit: Option<u64>,
}

impl SkippedFile {
    /// A file left out for a reason other than its size.
    pub fn new(path: &str, reason: &'static str) -> SkippedFile {
        SkippedFile { path: path.to_owned(), reason, bytes: None, nodes_limit: None }
    }

    /// A minified script.
    pub fn minified(path: &str) -> SkippedFile {
        SkippedFile { path: path.to_owned(), reason: crate::domain::minified::MINIFIED, bytes: None, nodes_limit: None }
    }

    /// A file of `bytes` bytes, over the size limit.
    pub fn too_large(path: &str, bytes: u64) -> SkippedFile {
        SkippedFile { path: path.to_owned(), reason: crate::domain::oversize::TOO_LARGE, bytes: Some(bytes), nodes_limit: None }
    }
}

impl SkippedFile {
    /// A file whose syntax tree has more than `limit` nodes.
    pub fn too_complex(path: &str, limit: u64) -> SkippedFile {
        SkippedFile { path: path.to_owned(), reason: crate::domain::oversize::TOO_COMPLEX, bytes: None, nodes_limit: Some(limit) }
    }
}

impl GateResult {
    /// A result with no output; unset fields keep their defaults. The type is the name, as in Java.
    pub fn new(name: &str, status: GateStatus) -> GateResult {
        GateResult {
            name: name.to_owned(),
            gate_type: name.to_owned(),
            status,
            command: Vec::new(),
            exit_code: 0,
            duration: Duration::ZERO,
            stdout: String::new(),
            stderr: String::new(),
            summary: None,
            scope: None,
            prerequisite: None,
            errors: None,
            warnings: None,
            findings: GateFindings::default(),
            sections: Vec::new(),
            rules: Vec::new(),
            skipped_files: Vec::new(),
            files: None,
            suppressed: Vec::new(),
            project_rules_not_run: 0,
        }
    }

    pub fn passed(&self) -> bool {
        self.status == GateStatus::Passed
    }

    pub fn with_type(self, gate_type: &str) -> GateResult {
        GateResult { gate_type: gate_type.to_owned(), ..self }
    }

    pub fn with_scope(self, scope: GateScope) -> GateResult {
        GateResult { scope: Some(scope), ..self }
    }

    pub fn with_duration(self, duration: Duration) -> GateResult {
        GateResult { duration, ..self }
    }

    /// The findings a report lists at `threshold`. A gate that did not pass with only hidden
    /// findings shows them all, so a failure never lists nothing.
    pub fn visible_findings(&self, threshold: SeverityThreshold) -> Visible<'_> {
        let visible = self.findings.visible(threshold);
        if self.passed() || !visible.items.is_empty() {
            return visible;
        }
        self.findings.visible(SeverityThreshold::Info)
    }
}

/// A gate that has run or will run. `independent` gates read sources only and could run beside
/// others; the Rust runner runs every gate in order, which gives the same report.
pub trait QualityGate {
    fn name(&self) -> &str;
    fn execute(&self, project: &Project) -> GateResult;
}

/// Persists a rendered report to a file.
pub trait ReportSink {
    fn persist(&self, target: &std::path::Path, content: &str) -> Result<(), String>;
}

/// The results of one check run, with the edited paths of a partial check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckReport {
    pub project: Project,
    pub results: Vec<GateResult>,
    pub partial_paths: Vec<String>,
}

impl CheckReport {
    pub fn new(project: Project, results: Vec<GateResult>) -> CheckReport {
        CheckReport { project, results, partial_paths: Vec::new() }
    }

    /// Passed when every gate that ran passed; skipped gates do not count.
    pub fn passed(&self) -> bool {
        self.results.iter().filter(|r| r.status != GateStatus::Skipped).all(GateResult::passed)
    }

    pub fn status_name(&self) -> &'static str {
        if self.passed() { "PASSED" } else { "FAILED" }
    }

    pub fn count(&self, wanted: GateStatus) -> usize {
        self.results.iter().filter(|result| result.status == wanted).count()
    }

    /// The sum of reported error counts, or `None` when no gate reported one.
    pub fn total_errors(&self) -> Option<u32> {
        total(self.results.iter().map(|result| result.errors))
    }

    pub fn total_warnings(&self) -> Option<u32> {
        total(self.results.iter().map(|result| result.warnings))
    }

    pub fn failed_count(&self) -> usize {
        self.results
            .iter()
            .filter(|r| r.status != GateStatus::Passed && r.status != GateStatus::Skipped)
            .count()
    }
}

fn total(counts: impl Iterator<Item = Option<u32>>) -> Option<u32> {
    counts.flatten().fold(None, |sum, count| Some(sum.unwrap_or(0) + count))
}

/// Which captured output a rendered gate shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputVisibility {
    None,
    Findings,
    Tail,
    Full,
}

impl OutputVisibility {
    /// Everything at info level, nothing for a passed gate, the findings when some are visible
    /// (with the output too when the gate could not analyse everything), otherwise the tail.
    pub fn of(result: &GateResult, threshold: SeverityThreshold) -> OutputVisibility {
        if threshold == SeverityThreshold::Info {
            OutputVisibility::Full
        } else if result.passed() {
            OutputVisibility::None
        } else if result.visible_findings(threshold).items.is_empty() {
            OutputVisibility::Tail
        } else if result.status == GateStatus::ExecutionError {
            OutputVisibility::Full
        } else {
            OutputVisibility::Findings
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::path::PathBuf;

    fn report(statuses: &[GateStatus]) -> CheckReport {
        let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None);
        let results = statuses.iter().map(|status| GateResult::new("g", *status)).collect();
        CheckReport::new(project, results)
    }

    #[test]
    fn skipped_gates_do_not_fail_a_report_and_are_counted_apart() {
        let report = report(&[GateStatus::Passed, GateStatus::Skipped]);
        assert!(report.passed());
        assert_eq!((report.count(GateStatus::Passed), report.failed_count(), report.count(GateStatus::Skipped)), (1, 0, 1));
        assert_eq!(report.status_name(), "PASSED");
    }

    #[test]
    fn any_gate_that_ran_and_did_not_pass_fails_the_report() {
        for bad in [GateStatus::Failed, GateStatus::Unavailable, GateStatus::ExecutionError] {
            let report = report(&[GateStatus::Passed, bad]);
            assert!(!report.passed());
            assert_eq!(report.failed_count(), 1);
            assert_eq!(report.status_name(), "FAILED");
        }
    }

    #[test]
    fn statuses_and_scopes_have_their_report_names() {
        assert_eq!(GateStatus::ExecutionError.name(), "EXECUTION_ERROR");
        assert_eq!(GateStatus::Unavailable.name(), "UNAVAILABLE");
        assert_eq!(GateScope::Narrowed.label(), "narrowed");
        assert_eq!(GateScope::Skipped.label(), "skipped");
        assert_eq!(GateScope::Full.label(), "full");
    }

    #[test]
    fn severity_is_parsed_ignoring_case() {
        assert_eq!(SeverityThreshold::parse("ERROR"), Ok(SeverityThreshold::Error));
        assert_eq!(SeverityThreshold::parse("Info").map(SeverityThreshold::id), Ok("info"));
        assert_eq!(SeverityThreshold::parse("warning").map(SeverityThreshold::id), Ok("warning"));
        assert!(SeverityThreshold::parse("loud").is_err());
    }

    #[test]
    fn output_is_shown_in_full_at_info_never_for_a_pass_and_as_a_tail_otherwise() {
        let passed = GateResult::new("g", GateStatus::Passed);
        let failed = GateResult::new("g", GateStatus::Failed);
        assert_eq!(OutputVisibility::of(&passed, SeverityThreshold::Info), OutputVisibility::Full);
        assert_eq!(OutputVisibility::of(&passed, SeverityThreshold::Warning), OutputVisibility::None);
        assert_eq!(OutputVisibility::of(&failed, SeverityThreshold::Error), OutputVisibility::Tail);
    }

    #[test]
    fn totals_are_empty_until_a_gate_reports_a_count() {
        let mut counted = GateResult::new("a", GateStatus::Failed);
        counted.errors = Some(2);
        counted.warnings = Some(1);
        let mut other = GateResult::new("b", GateStatus::Failed);
        other.errors = Some(3);
        let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None);
        let report = CheckReport::new(project.clone(), vec![counted, other, GateResult::new("c", GateStatus::Passed)]);
        assert_eq!((report.total_errors(), report.total_warnings()), (Some(5), Some(1)));
        let none = CheckReport::new(project, vec![GateResult::new("c", GateStatus::Passed)]);
        assert_eq!((none.total_errors(), none.total_warnings()), (None, None));
    }

    #[test]
    fn a_failed_gate_whose_findings_are_all_hidden_shows_them_and_a_passed_gate_does_not() {
        use crate::domain::finding::{Finding, FindingSeverity};
        let note = Finding {
            tool: "t".to_owned(),
            rule_id: "r".to_owned(),
            severity: FindingSeverity::Note,
            message: "m".to_owned(),
            file: None,
            line: None,
            column: None,
            help_uri: None,
            path: Vec::new(),
            flow_confidence: None, certainty: crate::domain::finding::Certainty::High, test_code: false,
            assumptions: Vec::new(),
        };
        let failed = GateResult { findings: GateFindings::of(vec![note.clone()]), ..GateResult::new("g", GateStatus::Failed) };
        assert_eq!(failed.visible_findings(SeverityThreshold::Warning).items.len(), 1);
        assert_eq!(OutputVisibility::of(&failed, SeverityThreshold::Warning), OutputVisibility::Findings);
        let errored = GateResult { status: GateStatus::ExecutionError, ..failed.clone() };
        assert_eq!(OutputVisibility::of(&errored, SeverityThreshold::Warning), OutputVisibility::Full);
        let passed = GateResult { status: GateStatus::Passed, ..failed };
        assert_eq!(passed.visible_findings(SeverityThreshold::Warning).items.len(), 0);
    }

    #[test]
    fn a_result_is_changed_by_copy() {
        let result = GateResult::new("g", GateStatus::Passed)
            .with_type("pytest")
            .with_scope(GateScope::Full)
            .with_duration(Duration::from_millis(5));
        assert_eq!((result.gate_type.as_str(), result.scope, result.duration), ("pytest", Some(GateScope::Full), Duration::from_millis(5)));
    }
}
