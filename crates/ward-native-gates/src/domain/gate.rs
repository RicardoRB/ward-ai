//! What a native gate reports: a status, a summary and the findings. `ward-cli` maps it to its own
//! `GateResult`, because the CLI crate depends on this one and not the other way round.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Note,
}

/// One finding. `line` and `column` are 1-based when set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub gate: String,
    pub tool: String,
    pub rule: String,
    pub severity: Severity,
    pub message: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

/// A finding the project suppressed itself (#974): listed apart, never failing the gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suppressed {
    pub finding: Finding,
    /// Where the suppression is, such as `osv-scanner.toml`.
    pub by: String,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Passed,
    Failed,
    /// The gate could not verify anything; its summary says why.
    Skipped,
    ExecutionError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateOutcome {
    pub name: String,
    pub status: Status,
    pub summary: String,
    pub errors: usize,
    pub warnings: usize,
    pub findings: Vec<Finding>,
    /// Diagnostics the gate prints to stderr beside its findings, one line each.
    pub stderr: String,
    /// The findings the project suppressed itself; empty for a gate that has no such source.
    pub suppressed: Vec<Suppressed>,
}

impl GateOutcome {
    pub fn execution_error(name: &str, summary: &str) -> GateOutcome {
        GateOutcome { name: name.to_owned(), status: Status::ExecutionError, summary: summary.to_owned(), errors: 0, warnings: 0, findings: Vec::new(), stderr: String::new(), suppressed: Vec::new() }
    }

    /// FAILED when any finding is an error, PASSED otherwise, with the count in the summary.
    pub fn of_findings(name: &str, subject: &str, findings: Vec<Finding>) -> GateOutcome {
        let count = |wanted: Severity| findings.iter().filter(|finding| finding.severity == wanted).count();
        let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
        GateOutcome {
            name: name.to_owned(),
            status: if errors > 0 { Status::Failed } else { Status::Passed },
            summary: format!("{subject}, {} finding(s)", findings.len()),
            errors,
            warnings,
            findings,
            stderr: String::new(),
            suppressed: Vec::new(),
        }
    }
}
