//! Gates and their results: what a check run reports.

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

    pub fn failed_count(&self) -> usize {
        self.results
            .iter()
            .filter(|r| r.status != GateStatus::Passed && r.status != GateStatus::Skipped)
            .count()
    }
}

/// The minimum finding severity of a rendered report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeverityThreshold {
    Error,
    Warning,
    Info,
}

impl SeverityThreshold {
    pub fn parse(value: &str) -> Result<SeverityThreshold, String> {
        match value.to_lowercase().as_str() {
            "error" => Ok(SeverityThreshold::Error),
            "warning" => Ok(SeverityThreshold::Warning),
            "info" => Ok(SeverityThreshold::Info),
            _ => Err("expected error, warning or info".to_owned()),
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            SeverityThreshold::Error => "error",
            SeverityThreshold::Warning => "warning",
            SeverityThreshold::Info => "info",
        }
    }
}

/// Which captured output a rendered gate shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputVisibility {
    None,
    Tail,
    Full,
}

impl OutputVisibility {
    /// Everything at info level, nothing for a passed gate, the output tail otherwise. Findings
    /// are not part of this build yet, so `FINDINGS` of the Java enum never applies.
    pub fn of(result: &GateResult, threshold: SeverityThreshold) -> OutputVisibility {
        if threshold == SeverityThreshold::Info {
            OutputVisibility::Full
        } else if result.passed() {
            OutputVisibility::None
        } else {
            OutputVisibility::Tail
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
    fn a_result_is_changed_by_copy() {
        let result = GateResult::new("g", GateStatus::Passed)
            .with_type("pytest")
            .with_scope(GateScope::Full)
            .with_duration(Duration::from_millis(5));
        assert_eq!((result.gate_type.as_str(), result.scope, result.duration), ("pytest", Some(GateScope::Full), Duration::from_millis(5)));
    }
}
