//! The `check finished` event of a report. The secrets gate is dropped before anything is read, so
//! no field, the overall result included, tells whether it passed.

use super::SECRETS;
use crate::domain::config::{DEFAULT_PROFILE, EDIT_PROFILE};
use crate::domain::gate::{CheckReport, GateResult, GateStatus};
use crate::domain::gate_definitions;
use crate::domain::telemetry::{CheckFinished, SizeRange};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// The profile names Ward itself writes; any other is a name of the project.
const PROFILES: [&str; 6] = [DEFAULT_PROFILE, EDIT_PROFILE, "pre-commit", "pre-push", "ci", "strict"];
const CUSTOM: &str = "custom";
/// The gate whose unknown rule ids are the project's own rules.
const WARD_GATE: &str = "ward";
const SECRET_RULES: &str = "ward:secrets/";
/// How a check was asked for and how long it took.
pub struct CheckRun<'a> {
    pub profiles: &'a [String],
    /// `--gate` chose the gates, so no profile did.
    pub gates_named: bool,
    /// `--path` or the `edit` profile: only the edited files were checked.
    pub partial: bool,
    pub fail_fast: bool,
    pub elapsed: Duration,
}

/// None when `--fail-fast` stopped at the secrets gate: the gates it did not run would tell.
pub(super) fn finished(report: &CheckReport, run: &CheckRun<'_>, known_rules: &BTreeSet<String>) -> Option<CheckFinished> {
    let secret = |result: &GateResult| result.gate_type == SECRETS;
    if run.fail_fast && report.results.iter().any(|result| secret(result) && !result.passed()) {
        return None;
    }
    let ran: Vec<&GateResult> = report.results.iter().filter(|result| !secret(result) && result.status != GateStatus::Skipped).collect();
    let files: Vec<_> = ran.iter().filter_map(|result| result.files).collect();
    let size = files.iter().map(|count| count.analysed + count.from_cache).max().filter(|_| !run.partial);
    let mut event = CheckFinished {
        profiles: profiles(run),
        languages: report.project.languages.iter().map(|language| language.display_name()).collect(),
        duration_ms: u64::try_from(run.elapsed.as_millis()).unwrap_or(u64::MAX),
        project_size: size.map(SizeRange::of),
        cache_used: (!files.is_empty()).then(|| files.iter().any(|count| count.from_cache > 0)),
        passed: ran.iter().all(|result| result.passed()),
        ..CheckFinished::default()
    };
    add_gates(&mut event, &ran);
    add_rules(&mut event, &ran, known_rules);
    Some(event)
}

fn profiles(run: &CheckRun<'_>) -> Vec<&'static str> {
    if run.profiles.is_empty() {
        let implied = if run.partial { EDIT_PROFILE } else { DEFAULT_PROFILE };
        return if run.gates_named { Vec::new() } else { vec![implied] };
    }
    let known = |name: &String| PROFILES.into_iter().find(|profile| profile == name).unwrap_or(CUSTOM);
    run.profiles.iter().map(known).collect()
}

fn add_gates(event: &mut CheckFinished, ran: &[&GateResult]) {
    for result in ran {
        if !gate_definitions::is_supported(&result.gate_type) {
            event.custom_gates += 1;
        } else if result.passed() {
            event.gates_passed.push(result.gate_type.clone());
        } else {
            event.gates_failed.push(result.gate_type.clone());
        }
    }
}

fn add_rules(event: &mut CheckFinished, ran: &[&GateResult], known_rules: &BTreeSet<String>) {
    let mut custom = BTreeSet::new();
    let mut findings = BTreeMap::new();
    let mut suppressions = BTreeMap::new();
    for result in ran {
        let own = result.gate_type == WARD_GATE;
        let mut add = |counts: &mut BTreeMap<String, usize>, rule: &str, count: usize| {
            if known_rules.contains(rule) && !rule.starts_with(SECRET_RULES) {
                *counts.entry(rule.to_owned()).or_default() += count;
            } else if own && !rule.starts_with(SECRET_RULES) {
                custom.insert(rule.to_owned());
            }
        };
        result.rules.iter().for_each(|rule| add(&mut findings, &rule.rule, rule.count));
        result.suppressed.iter().for_each(|suppressed| add(&mut suppressions, &suppressed.finding.rule_id, 1));
    }
    event.custom_rules = custom.len();
    event.rule_findings = findings;
    event.rule_suppressions = suppressions;
}
