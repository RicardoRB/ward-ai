//! `ward check`: its options, its arguments and their conversion.

use super::scan::{Found, Opt, Scanner, HELP, VERBOSE, VERSION, flag, many, one, parse_format, parse_jobs, parse_max_findings, split, Convert};
use super::{Action, Format, Topic};
use crate::domain::finding::SeverityThreshold;
use std::path::PathBuf;

/// `--scope`: which findings the `ward` gate keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeFilter {
    All,
    Production,
}

pub(super) fn parse_scope(value: &str) -> Option<ScopeFilter> {
    match value.to_lowercase().as_str() {
        "all" => Some(ScopeFilter::All),
        "production" => Some(ScopeFilter::Production),
        _ => None,
    }
}

/// What `ward check` adds to what it reports.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReportDetail {
    /// `--show-low-confidence`: list the findings of low confidence in the text report.
    pub low_confidence: bool,
    /// `--timings`: the time per phase, rule and file on stderr at the end.
    pub timings: bool,
}

/// The options of `ward check`, converted and checked one by one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckArgs {
    pub directory: Option<PathBuf>,
    pub format: Format,
    pub severity: SeverityThreshold,
    /// `--scope production` keeps the findings in production code only.
    pub scope: ScopeFilter,
    pub profiles: Vec<String>,
    pub gates: Vec<String>,
    pub paths: Vec<PathBuf>,
    pub fail_fast: bool,
    /// Threads wanted; 0 is `auto`. The runner is serial, so this changes nothing yet.
    pub jobs: usize,
    pub learn_after: Option<i32>,
    pub offline: bool,
    pub output: Option<PathBuf>,
    pub max_findings: Option<i32>,
    /// `--rule`: list only the findings of these rule ids.
    pub rules: Vec<String>,
    pub detail: ReportDetail,
    /// `--trace-file`: where to write the trace of the run.
    pub trace_file: Option<PathBuf>,
}

static CHECK_OPTIONS: [Opt; 19] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    flag("--fail-fast", None),
    flag("--offline", None),
    flag("--timings", None),
    flag("--show-low-confidence", None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--format", None, "<format>", Convert::Format),
    one("--severity", None, "<severity>", Convert::Severity),
    one("--scope", None, "<scope>", Convert::Scope),
    one("--jobs", None, "<n>", Convert::Jobs),
    one("--learn-after", None, "<n>", Convert::LearnAfter),
    one("--max-findings", None, "<n>", Convert::MaxFindings),
    one("--output", None, "<path>", Convert::Text),
    one("--trace-file", None, "<path>", Convert::Text),
    many("--gate", "<name>"),
    many("--path", "<path>"),
    many("--rule", "<id>"),
];

static PROFILE: Opt = many("--profile", "<profiles>");

pub(super) fn check_action(rest: &[String], base: usize, jobs_default: Option<&str>) -> Action {
    let options: Vec<&Opt> = CHECK_OPTIONS.iter().chain(std::iter::once(&PROFILE)).collect();
    match Scanner::new(options, rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::Check },
        Ok(found) if found.has(HELP) => Action::Help(Topic::Check),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => match check_args(&found, jobs_default) {
            Ok(args) => Action::Check(args),
            Err(message) => Action::Error { message, topic: Topic::Check },
        },
    }
}

fn check_args(found: &Found, jobs_default: Option<&str>) -> Result<CheckArgs, String> {
    let jobs_text = found.last("--jobs").or(jobs_default).unwrap_or("auto");
    let jobs = parse_jobs(jobs_text)
        .map_err(|cause| format!("Invalid value for option '--jobs': cannot convert '{jobs_text}' to int ({cause})"))?;
    Ok(CheckArgs {
        directory: found.last("--directory").map(PathBuf::from),
        format: found.last("--format").and_then(parse_format).unwrap_or(Format::Text),
        severity: found.last("--severity").and_then(|v| SeverityThreshold::parse(v).ok()).unwrap_or(SeverityThreshold::Warning),
        scope: found.last("--scope").and_then(parse_scope).unwrap_or(ScopeFilter::All),
        profiles: split(&found.all("--profile")),
        gates: split(&found.all("--gate")),
        paths: found.all("--path").into_iter().map(PathBuf::from).collect(),
        fail_fast: found.has("--fail-fast"),
        jobs,
        learn_after: found.last("--learn-after").and_then(|v| v.parse().ok()),
        offline: found.has("--offline"),
        output: found.last("--output").map(PathBuf::from),
        max_findings: found.last("--max-findings").and_then(|v| parse_max_findings(v).ok()),
        rules: split(&found.all("--rule")),
        detail: ReportDetail { low_confidence: found.has("--show-low-confidence"), timings: found.has("--timings") },
        trace_file: found.last("--trace-file").map(PathBuf::from),
    })
}
