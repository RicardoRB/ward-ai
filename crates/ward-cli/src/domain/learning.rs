//! Learning from repeated failures: a rule that failed in `threshold` separate occurrences and is
//! fixed again prompts the agent once to record how to avoid it.

use crate::domain::calendar::{DAYS_FROM_ERA_START_TO_EPOCH, DAYS_PER_CENTURY, DAYS_PER_COMMON_YEAR, DAYS_PER_ERA, DAYS_PER_FIVE_MONTHS, DAYS_PER_FOUR_YEARS, DAY_FIELD, HOUR_FIELD, LEAP_YEAR_CYCLE, MARCH, MINUTE_FIELD, MONTHS_PER_FIVE_MONTH_GROUP, MONTHS_PER_YEAR, MONTH_FIELD, NANOS_PER_MICRO, NANOS_PER_MILLI, SECONDS_PER_DAY, SECONDS_PER_HOUR, SECONDS_PER_MINUTE, SECOND_FIELD, YEARS_PER_ERA, YEAR_FIELD};
use crate::domain::gate::{CheckReport, GateResult, GateStatus};
use crate::domain::gate_definitions;
use std::collections::BTreeMap;

/// The store format version this release reads and writes.
pub const FORMAT_VERSION: u32 = 2;
/// Summaries are cut to this many characters.
pub const MAX_SUMMARY_LENGTH: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LearningState {
    Failing,
    Resolved,
}

impl LearningState {
    pub fn name(self) -> &'static str {
        match self {
            LearningState::Failing => "FAILING",
            LearningState::Resolved => "RESOLVED",
        }
    }

    pub fn parse(name: &str) -> Option<LearningState> {
        match name {
            "FAILING" => Some(LearningState::Failing),
            "RESOLVED" => Some(LearningState::Resolved),
            _ => None,
        }
    }
}

/// One tracked failure; `first_seen` and `last_seen` are instants in the form `Instant.toString`
/// of Java writes, which sort in time order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearningRecord {
    pub key: String,
    pub gate: String,
    pub rule: String,
    pub summary: String,
    pub occurrences: u32,
    pub state: LearningState,
    pub first_seen: String,
    pub last_seen: String,
    pub prompted: bool,
}

impl LearningRecord {
    fn with_state(&self, state: LearningState, seen: &str, prompted: bool) -> LearningRecord {
        LearningRecord { state, last_seen: seen.to_owned(), prompted, ..self.clone() }
    }
}

/// The persisted records, by `<gate>:<rule>`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LearningLedger {
    pub records: BTreeMap<String, LearningRecord>,
}

/// A recurring rule finding to show the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearningPrompt {
    pub key: String,
    pub gate: String,
    pub rule: String,
    pub occurrences: u32,
    pub summary: String,
}

impl LearningPrompt {
    /// The instruction asking the agent to record how to avoid this problem.
    pub fn instruction(&self) -> String {
        format!(
            "Ward: the `{}` rule `{}` was violated in {} separate occurrences and is now fixed. Example: \"{}\". Add a concise coding rule to AGENTS.md that prevents this problem. Describe the code to write or avoid; do not write a rule about running the gate, Ward, or any command. Do not duplicate an existing rule.",
            self.gate, self.rule, self.occurrences, self.summary
        )
    }
}

/// The result of applying a report: the updated ledger, the prompts, and store problems.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LearningOutcome {
    pub ledger: LearningLedger,
    pub prompts: Vec<LearningPrompt>,
    pub warnings: Vec<String>,
}

/// Persists ledgers.
pub trait LearningStore {
    /// The ledger of `root`; `None` when none was saved.
    ///
    /// # Errors
    /// A message when the store cannot be read or holds an invalid ledger.
    fn load(&self, root: &std::path::Path) -> Result<Option<LearningLedger>, String>;

    /// # Errors
    /// A message when the store cannot be written.
    fn save(&self, root: &std::path::Path, ledger: &LearningLedger) -> Result<(), String>;
}

/// Updates `ledger` with the rule findings of `report` at instant `now`; gates that were not
/// evaluated keep their records. `threshold` is at least 1.
pub fn apply(ledger: &LearningLedger, report: &CheckReport, threshold: u32, now: &str) -> LearningOutcome {
    let mut records = ledger.records.clone();
    let mut prompts = Vec::new();
    for result in &report.results {
        if !matches!(result.status, GateStatus::Passed | GateStatus::Failed) {
            continue;
        }
        let rules = rules(result);
        if result.status == GateStatus::Failed && rules.is_empty() {
            // No rule findings to compare against, so nothing can resolve.
            continue;
        }
        for (rule, message) in &rules {
            let key = format!("{}:{rule}", result.gate_type);
            let next = failing(records.get(&key), &result.gate_type, rule, message, now);
            records.insert(key, next);
        }
        let reported: Vec<&str> = rules.iter().map(|(rule, _)| rule.as_str()).collect();
        prompts.extend(resolve(&mut records, &result.gate_type, &reported, threshold, now));
    }
    LearningOutcome { ledger: LearningLedger { records }, prompts, warnings: Vec::new() }
}

/// The first message of each learnable rule a failed gate reported, in report order.
fn rules(result: &GateResult) -> Vec<(String, String)> {
    let mut rules: Vec<(String, String)> = Vec::new();
    if result.status != GateStatus::Failed {
        return rules;
    }
    for finding in result.findings.items() {
        let learnable = gate_definitions::learnable(&finding.tool) && finding.rule_id != finding.tool;
        if learnable && !rules.iter().any(|(rule, _)| *rule == finding.rule_id) {
            rules.push((finding.rule_id.clone(), finding.message.clone()));
        }
    }
    rules
}

/// Counts a new occurrence after a resolution, or refreshes an ongoing failure.
fn failing(current: Option<&LearningRecord>, gate: &str, rule: &str, message: &str, now: &str) -> LearningRecord {
    if let Some(record) = current.filter(|record| record.state != LearningState::Resolved) {
        return record.with_state(LearningState::Failing, now, record.prompted);
    }
    let summary = if message.trim().is_empty() { rule } else { message };
    LearningRecord {
        key: format!("{gate}:{rule}"),
        gate: gate.to_owned(),
        rule: rule.to_owned(),
        summary: truncate(summary),
        occurrences: current.map_or(1, |record| record.occurrences + 1),
        state: LearningState::Failing,
        first_seen: current.map_or_else(|| now.to_owned(), |record| record.first_seen.clone()),
        last_seen: now.to_owned(),
        prompted: current.is_some_and(|record| record.prompted),
    }
}

/// Resolves the failing records of `gate` whose rule this run no longer reported.
fn resolve(records: &mut BTreeMap<String, LearningRecord>, gate: &str, reported: &[&str], threshold: u32, now: &str) -> Vec<LearningPrompt> {
    let mut prompts = Vec::new();
    for record in records.values_mut() {
        if record.gate != gate || record.state != LearningState::Failing || reported.contains(&record.rule.as_str()) {
            continue;
        }
        let emit = !record.prompted && record.occurrences >= threshold;
        if emit {
            prompts.push(LearningPrompt {
                key: record.key.clone(),
                gate: record.gate.clone(),
                rule: record.rule.clone(),
                occurrences: record.occurrences,
                summary: record.summary.clone(),
            });
        }
        *record = record.with_state(LearningState::Resolved, now, record.prompted || emit);
    }
    prompts
}

/// The first 200 UTF-16 units, as `String.substring` counts them.
fn truncate(value: &str) -> String {
    let units: Vec<u16> = value.encode_utf16().collect();
    if units.len() <= MAX_SUMMARY_LENGTH {
        return value.to_owned();
    }
    String::from_utf16_lossy(&units[..MAX_SUMMARY_LENGTH])
}

/// `seconds` and `nanos` after the Unix epoch in the form of Java's `Instant.toString`:
/// `2026-12-05T10:15:30Z`, with three, six or nine fraction digits when there is a fraction.
pub fn instant(seconds: u64, nanos: u32) -> String {
    let days = seconds / SECONDS_PER_DAY;
    let rest = seconds % SECONDS_PER_DAY;
    let (year, month, day) = civil(days);
    let fraction = match nanos {
        0 => String::new(),
        n if n % NANOS_PER_MILLI == 0 => format!(".{:03}", n / NANOS_PER_MILLI),
        n if n % NANOS_PER_MICRO == 0 => format!(".{:06}", n / NANOS_PER_MICRO),
        n => format!(".{n:09}"),
    };
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}{fraction}Z", rest / SECONDS_PER_HOUR, rest % SECONDS_PER_HOUR / SECONDS_PER_MINUTE, rest % SECONDS_PER_MINUTE)
}

/// The proleptic Gregorian date of a day count since 1970-01-01 (Howard Hinnant's algorithm).
fn civil(days: u64) -> (u64, u64, u64) {
    let shifted = days + DAYS_FROM_ERA_START_TO_EPOCH;
    let era = shifted / DAYS_PER_ERA;
    let day_of_era = shifted % DAYS_PER_ERA;
    let year_of_era = (day_of_era - day_of_era / DAYS_PER_FOUR_YEARS + day_of_era / DAYS_PER_CENTURY - day_of_era / (DAYS_PER_ERA - 1)) / DAYS_PER_COMMON_YEAR;
    let day_of_year = day_of_era - (DAYS_PER_COMMON_YEAR * year_of_era + year_of_era / LEAP_YEAR_CYCLE - year_of_era / 100);
    let month_index = (MONTHS_PER_FIVE_MONTH_GROUP * day_of_year + 2) / DAYS_PER_FIVE_MONTHS;
    let day = day_of_year - (DAYS_PER_FIVE_MONTHS * month_index + 2) / MONTHS_PER_FIVE_MONTH_GROUP + 1;
    let month = if month_index < 10 { month_index + MARCH } else { month_index + MARCH - MONTHS_PER_YEAR };
    let year = year_of_era + era * YEARS_PER_ERA + u64::from(month <= 2);
    (year, month, day)
}

/// Whether `text` has the shape of an instant [`instant`] writes.
pub fn is_instant(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits = |range: std::ops::Range<usize>| range.into_iter().all(|at| bytes.get(at).is_some_and(u8::is_ascii_digit));
    let separators = [(YEAR_FIELD.end, b'-'), (MONTH_FIELD.end, b'-'), (DAY_FIELD.end, b'T'), (HOUR_FIELD.end, b':'), (MINUTE_FIELD.end, b':')];
    let fields = [YEAR_FIELD, MONTH_FIELD, DAY_FIELD, HOUR_FIELD, MINUTE_FIELD, SECOND_FIELD];
    let base = bytes.len() > SECOND_FIELD.end && fields.into_iter().all(digits);
    let fraction = &text.get(SECOND_FIELD.end..text.len().saturating_sub(1)).unwrap_or("");
    let fraction_ok = fraction.is_empty() || (fraction.starts_with('.') && fraction.len() > 1 && fraction[1..].bytes().all(|b| b.is_ascii_digit()));
    base && separators.iter().all(|(at, byte)| bytes[*at] == *byte) && text.ends_with('Z') && fraction_ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::finding::{Finding, FindingSeverity, GateFindings};
    use crate::domain::project::{BuildTool, Framework, Language, Project};
    use std::path::PathBuf;

    fn finding(rule: &str) -> Finding {
        Finding {
            tool: "ward".to_owned(),
            rule_id: rule.to_owned(),
            severity: FindingSeverity::Error,
            message: format!("{rule} message"),
            file: None,
            line: None,
            column: None,
            help_uri: None,
            path: Vec::new(),
            flow_confidence: None, certainty: crate::domain::finding::Certainty::High, test_code: false,
            assumptions: Vec::new(),
        }
    }

    fn report(rules: &[&str]) -> CheckReport {
        let status = if rules.is_empty() { GateStatus::Passed } else { GateStatus::Failed };
        let result = GateResult { findings: GateFindings::of(rules.iter().map(|rule| finding(rule)).collect()), ..GateResult::new("ward", status) };
        CheckReport::new(Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Uv, Framework::None), vec![result])
    }

    #[test]
    fn a_rule_fixed_after_three_separate_failures_prompts_once() {
        let mut ledger = LearningLedger::default();
        for round in 0..3 {
            ledger = apply(&ledger, &report(&["a"]), 3, &instant(round * 2, 0)).ledger;
            let fixed = apply(&ledger, &report(&[]), 3, &instant(round * 2 + 1, 0));
            assert_eq!(fixed.prompts.len(), usize::from(round == 2), "round {round}");
            ledger = fixed.ledger;
        }
        let record = &ledger.records["ward:a"];
        assert_eq!((record.occurrences, record.state, record.prompted), (3, LearningState::Resolved, true));
        assert_eq!(record.first_seen, "1970-01-01T00:00:00Z");
        ledger = apply(&ledger, &report(&["a"]), 3, &instant(9, 0)).ledger;
        assert!(apply(&ledger, &report(&[]), 3, &instant(10, 0)).prompts.is_empty());
    }

    #[test]
    fn an_ongoing_failure_counts_once_and_the_instruction_names_the_rule() {
        let first = apply(&LearningLedger::default(), &report(&["a", "a", "b"]), 1, "t1").ledger;
        let again = apply(&first, &report(&["a"]), 1, "t2");
        assert_eq!(again.ledger.records["ward:a"].occurrences, 1);
        assert_eq!(again.prompts.len(), 1);
        assert!(again.prompts[0].instruction().starts_with("Ward: the `ward` rule `b` was violated in 1 separate occurrences"));
        let failed_without_rules = CheckReport::new(report(&[]).project, vec![GateResult::new("tests", GateStatus::Failed)]);
        assert!(apply(&first, &failed_without_rules, 1, "t3").ledger == first);
    }

    #[test]
    fn instants_have_the_java_form() {
        assert_eq!(instant(0, 0), "1970-01-01T00:00:00Z");
        assert_eq!(instant(1_796_463_930, 123_000_000), "2026-12-05T09:45:30.123Z");
        assert_eq!(instant(951_782_400, 1_000), "2000-02-29T00:00:00.000001Z");
        assert_eq!(instant(4_107_542_399, 5), "2100-02-28T23:59:59.000000005Z");
        assert!(is_instant("2026-12-05T09:45:30.123Z") && is_instant("1970-01-01T00:00:00Z"));
        assert!(!is_instant("2026-12-05 09:45:30Z") && !is_instant("x") && !is_instant("2026-12-05T09:45:30.Z"));
        assert_eq!(truncate(&"é".repeat(250)).chars().count(), 200);
    }
}
