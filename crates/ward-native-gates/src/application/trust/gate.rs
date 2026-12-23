//! The `dependency-trust` gate. A scan that could not verify is a skipped gate that says so: never
//! a pass, and never a finding.

use super::scan::{NotChecked, Outcome, TrustOptions, TrustResult, TrustScan, Untrusted};
use crate::application::vulnerability::ScanTarget;
use crate::domain::gate::{Finding, GateOutcome, Severity, Status};

const TOOL: &str = "ward";
/// How many packages the summary names for each reason.
const SAMPLE: usize = 5;

pub struct TrustGate<'a> {
    pub name: String,
    pub scan: TrustScan<'a>,
    pub options: TrustOptions,
}

impl TrustGate<'_> {
    pub fn execute(&self, targets: &[ScanTarget]) -> GateOutcome {
        match self.scan.scan(targets, &self.options) {
            Ok(Outcome::Checked(result)) => self.report(&result),
            Ok(Outcome::Unverified(reason)) => {
                let summary = format!("could not verify dependencies, {reason}");
                GateOutcome { status: Status::Skipped, summary, ..GateOutcome::of_findings(&self.name, "", Vec::new()) }
            }
            Err(error) => {
                log::info!("event=dependency-trust outcome=execution-error");
                GateOutcome::execution_error(&self.name, &error.to_string())
            }
        }
    }

    fn report(&self, result: &TrustResult) -> GateOutcome {
        let findings = result.untrusted.iter().map(|found| self.finding(found)).collect();
        GateOutcome { summary: summary(result), ..GateOutcome::of_findings(&self.name, "", findings) }
    }

    fn finding(&self, found: &Untrusted) -> Finding {
        Finding {
            gate: self.name.clone(),
            tool: TOOL.to_owned(),
            rule: found.rule.to_owned(),
            severity: Severity::Error,
            message: found.message.clone(),
            file: Some(found.file.clone()),
            line: found.line,
            column: None,
        }
    }
}

fn summary(result: &TrustResult) -> String {
    let checked: usize = result.checked.values().sum();
    let mut text = format!("{checked} packages checked");
    if checked > 0 {
        let registries: Vec<String> = result.checked.iter().map(|(ecosystem, count)| format!("{} {count}", ecosystem.osv_name())).collect();
        text.push_str(&format!(" ({})", registries.join(", ")));
    }
    match result.untrusted.len() {
        0 if checked == 0 => {}
        0 => text.push_str(", all trusted"),
        untrusted => text.push_str(&format!(", {untrusted} untrusted")),
    }
    if !result.not_checked.is_empty() {
        text.push_str(&format!("; not checked: {}", by_reason(&result.not_checked)));
    }
    text
}

/// What was not checked grouped by reason, naming a few of each and counting the rest.
fn by_reason(not_checked: &[NotChecked]) -> String {
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for item in not_checked {
        match groups.iter_mut().find(|(reason, _)| *reason == item.reason) {
            Some((_, subjects)) => subjects.push(&item.subject),
            None => groups.push((&item.reason, vec![&item.subject])),
        }
    }
    let texts: Vec<String> = groups
        .iter()
        .map(|(reason, subjects)| {
            let more = subjects.len().saturating_sub(SAMPLE);
            let shown = subjects.iter().take(SAMPLE).copied().collect::<Vec<_>>().join(", ");
            let shown = if more > 0 { format!("{shown}, and {more} more") } else { shown };
            format!("{} ({shown}): {reason}", subjects.len())
        })
        .collect();
    texts.join("; ")
}
