//! Turns a run of the `ward` gate into its gate result: status, summary, details, sections and
//! findings.

use super::suppressed::Suppressed;
use crate::domain::config::FailOn;
use crate::domain::finding::{Certainty, Finding, FindingSeverity, FindingStep, GateFindings, GateSection, RuleCount, SuppressedFinding, rule_counts};
use crate::domain::gate::{FileCounts, GateResult, GateStatus, SkippedFile};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisSeverity};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition, RuleExecutionError, RuleNotRun, RuleRunResult};

const TOOL: &str = "ward";
/// The rule id a frontend gives to a file it cannot parse.
const SYNTAX_RULE_ID: &str = "syntax";
const NO_CATEGORY: &str = "other";

/// The execution error of a rule set whose configuration has `problems`.
pub fn configuration_error(name: &str, problems: &[String]) -> GateResult {
    GateResult {
        summary: Some(format!("{} rule configuration error(s)", problems.len())),
        stderr: problems.join("\n"),
        ..GateResult::new(name, GateStatus::ExecutionError)
    }
}

/// The gate result of `run`, the run of `rules` by the gate called `name`.
pub fn result(name: &str, run: &RuleRunResult, rules: &[RuleDefinition]) -> GateResult {
    let findings: Vec<Finding> = run.findings().iter().map(to_finding).collect();
    let errors = count(&findings, FindingSeverity::Error);
    let warnings = count(&findings, FindingSeverity::Warning);
    GateResult {
        summary: Some(summary(run, rules.len(), &findings)),
        stderr: details(run, rules),
        errors: Some(errors),
        warnings: Some(warnings),
        findings: GateFindings::of(findings),
        sections: sections(run.findings(), rules),
        rules: rule_summary(run.findings(), rules),
        ..GateResult::new(name, status(run, errors))
    }
}

/// `result` failing on its confident warnings too when the check says `fail-on = "warning"`.
/// Findings of low certainty are never counted, so they never fail the gate.
pub fn with_fail_on(result: GateResult, fail_on: FailOn) -> GateResult {
    let warnings = result.warnings.unwrap_or(0);
    log::debug!("event=ward-fail-on level={fail_on:?} warnings={warnings} status={:?}", result.status);
    if fail_on == FailOn::Warning && warnings > 0 && result.status == GateStatus::Passed {
        return GateResult { status: GateStatus::Failed, ..result };
    }
    result
}

/// `run` with more execution errors, such as the files that were not analysed.
pub fn with_errors(run: RuleRunResult, more: Vec<RuleExecutionError>) -> RuleRunResult {
    if more.is_empty() {
        return run;
    }
    let errors = run.execution_errors().iter().cloned().chain(more).collect();
    RuleRunResult::new(run.findings().to_vec(), errors, run.not_run().to_vec())
}

/// `result` with the files the run analysed, took from the cache and left out, all counted in its
/// summary: `, 12 file(s) analysed, 30 read from the cache, 3 skipped (2 minified, 1 over the size
/// limit)`.
pub fn with_files(result: GateResult, counts: FileCounts, skipped: Vec<SkippedFile>) -> GateResult {
    let counted = counts.describe(&skipped);
    let summary = result.summary.map(|summary| format!("{summary}, {counted}"));
    GateResult { summary, skipped_files: skipped, files: Some(counts), ..result }
}

/// `result` of a check after an edit, saying how many rules over the whole project wait for the
/// full check, if any.
pub fn with_waiting(result: GateResult, waiting: usize) -> GateResult {
    if waiting == 0 {
        return result;
    }
    let summary = result.summary.map(|summary| format!("{summary}, {waiting} project rule(s) wait for the full check"));
    GateResult { summary, project_rules_not_run: waiting, ..result }
}

/// `result` with the findings the project suppressed itself, which stay out of its counts and
/// status and are listed apart.
pub fn with_suppressed(result: GateResult, suppressed: &[Suppressed]) -> GateResult {
    if suppressed.is_empty() {
        return result;
    }
    let listed = suppressed.iter().map(|(finding, comment)| SuppressedFinding { finding: to_finding(finding), by: comment.directive.to_owned(), reason: comment.reason.clone() }).collect();
    let summary = result.summary.map(|summary| format!("{summary}, {} suppressed by the project", suppressed.len()));
    GateResult { summary, suppressed: listed, ..result }
}

/// Unanalysed code is never a pass: errors, then rules that cannot run, then the findings.
fn status(run: &RuleRunResult, errors: u32) -> GateStatus {
    if !run.execution_errors().is_empty() {
        GateStatus::ExecutionError
    } else if !run.not_run().is_empty() {
        GateStatus::Unavailable
    } else if errors > 0 {
        GateStatus::Failed
    } else {
        GateStatus::Passed
    }
}

fn summary(run: &RuleRunResult, rules: usize, findings: &[Finding]) -> String {
    if !run.execution_errors().is_empty() {
        return format!("{} analysis error(s)", run.execution_errors().len());
    }
    if !run.not_run().is_empty() {
        return format!("{} rule(s) not run", run.not_run().len());
    }
    let mut syntax_files: Vec<&str> = findings.iter().filter(|f| f.rule_id == SYNTAX_RULE_ID).filter_map(|f| f.file.as_deref()).collect();
    syntax_files.sort_unstable();
    syntax_files.dedup();
    let syntax = findings.iter().filter(|finding| finding.rule_id == SYNTAX_RULE_ID).count();
    let confident = findings.iter().filter(|finding| finding.certainty == Certainty::High).count();
    let counted = format!("{rules} rule(s), {} finding(s)", confident - syntax);
    if syntax_files.is_empty() { counted } else { format!("{counted}, {} file(s) without analysis", syntax_files.len()) }
}

/// One line per unit or rule that did not run, without source text.
fn details(run: &RuleRunResult, rules: &[RuleDefinition]) -> String {
    let errors = run.execution_errors().iter().map(error_line);
    let skipped = run.not_run().iter().map(|skipped| format!("{} not run: {}", skipped.rule_id, reason(skipped, rules)));
    errors.chain(skipped).collect::<Vec<_>>().join("\n")
}

pub fn error_line(error: &RuleExecutionError) -> String {
    let subject: Vec<&str> = [error.path.as_deref(), error.rule_id.as_deref()].into_iter().flatten().collect();
    format!("{}: {}", subject.join(" "), error.reason)
}

fn reason(skipped: &RuleNotRun, rules: &[RuleDefinition]) -> String {
    if skipped.missing != RuleCapability::Types {
        return format!("its frontend lacks {}", skipped.missing.name());
    }
    let mut languages: Vec<String> = rules
        .iter()
        .filter(|rule| rule.id() == skipped.rule_id)
        .flat_map(|rule| rule.languages().iter().map(|language| format!("{language:?}").to_uppercase()))
        .collect();
    languages.sort_unstable();
    format!("no native type resolver is registered for {} yet", languages.join(", "))
}

/// One section per category of `rules`, in name order, with the findings its rules reported. A
/// category whose rules found nothing is still listed, so the report shows it was checked.
fn sections(findings: &[AnalysisFinding], rules: &[RuleDefinition]) -> Vec<GateSection> {
    let mut categories: BTreeMap<&str, &str> = BTreeMap::new();
    for rule in rules {
        let category = if rule.category().is_empty() { NO_CATEGORY } else { rule.category() };
        categories.entry(rule.id()).or_insert(category);
    }
    let mut sections: BTreeMap<String, (u32, u32)> = categories.values().map(|name| ((*name).to_owned(), (0, 0))).collect();
    for finding in findings.iter().filter(|finding| finding.certainty() == Certainty::High) {
        let name = categories.get(finding.rule_id()).copied().unwrap_or(NO_CATEGORY);
        let (errors, warnings) = sections.entry(name.to_owned()).or_default();
        match finding.severity() {
            AnalysisSeverity::Error => *errors += 1,
            AnalysisSeverity::Warning => *warnings += 1,
            AnalysisSeverity::Note => {}
        }
    }
    sections.into_iter().map(|(name, (errors, warnings))| GateSection { name, errors, warnings }).collect()
}

/// The findings of high certainty per rule with the category of the rule (#1254).
fn rule_summary(findings: &[AnalysisFinding], rules: &[RuleDefinition]) -> Vec<RuleCount> {
    let category_of = |id: &str| {
        let category = rules.iter().find(|rule| rule.id() == id).map_or("", |rule| rule.category());
        (if category.is_empty() { NO_CATEGORY } else { category }).to_owned()
    };
    rule_counts(findings.iter().filter(|finding| finding.certainty() == Certainty::High).map(AnalysisFinding::rule_id), category_of)
}

fn count(findings: &[Finding], severity: FindingSeverity) -> u32 {
    u32::try_from(findings.iter().filter(|finding| finding.certainty == Certainty::High && finding.severity == severity).count()).unwrap_or(u32::MAX)
}

fn to_finding(finding: &AnalysisFinding) -> Finding {
    Finding {
        tool: TOOL.to_owned(),
        rule_id: finding.rule_id().to_owned(),
        severity: severity(finding.severity()),
        message: finding.message().to_owned(),
        file: finding.file().map(str::to_owned),
        line: finding.line().and_then(|line| u32::try_from(line).ok()),
        column: finding.column().and_then(|column| u32::try_from(column).ok()),
        help_uri: finding.help_uri().map(str::to_owned),
        path: finding.path().iter().map(|step| step_of(finding, step)).collect(),
        flow_confidence: finding.confidence().map(|confidence| confidence.key().to_owned()),
        assumptions: finding.assumptions().to_vec(),
        certainty: finding.certainty(),
        test_code: finding.is_test_code(),
    }
}

fn step_of(finding: &AnalysisFinding, step: &ward_analysis_api::domain::ir::FlowStep) -> FindingStep {
    FindingStep {
        file: step.file.clone().or_else(|| finding.file().map(str::to_owned)).unwrap_or_default(),
        line: u32::try_from(step.span.start_line()).unwrap_or(0),
        column: u32::try_from(step.span.start_column()).unwrap_or(0),
        message: step.message.clone(),
    }
}

fn severity(severity: AnalysisSeverity) -> FindingSeverity {
    match severity {
        AnalysisSeverity::Error => FindingSeverity::Error,
        AnalysisSeverity::Warning => FindingSeverity::Warning,
        AnalysisSeverity::Note => FindingSeverity::Note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, Confidence, FindingDetail, FlowStep, Span};

    #[test]
    fn files_are_counted_by_what_happened_to_them_in_the_summary() {
        let passed = GateResult { summary: Some("2 rule(s), 0 finding(s)".to_owned()), ..GateResult::new("ward", GateStatus::Passed) };
        let skipped = vec![SkippedFile::minified("a.min.js")];
        let counts = FileCounts { analysed: 12, from_cache: 30 };
        let result = with_files(passed.clone(), counts, skipped.clone());
        assert_eq!(
            (result.summary.as_deref(), result.skipped_files, result.files),
            (Some("2 rule(s), 0 finding(s), 12 file(s) analysed, 30 read from the cache, 1 skipped (1 minified)"), skipped, Some(counts))
        );
        let none = with_files(passed.clone(), counts, Vec::new());
        assert_eq!(none.summary.as_deref(), Some("2 rule(s), 0 finding(s), 12 file(s) analysed, 30 read from the cache"));
        let both = with_files(passed, counts, vec![SkippedFile::minified("a.min.js"), SkippedFile::too_large("B.java", 5_000_000), SkippedFile::too_large("C.java", 6_000_000)]);
        assert_eq!(both.summary.as_deref(), Some("2 rule(s), 0 finding(s), 12 file(s) analysed, 30 read from the cache, 3 skipped (1 minified, 2 over the size limit)"));
    }

    #[test]
    fn vendored_files_are_counted_apart_from_minified_ones() {
        let passed = GateResult { summary: Some("2 rule(s), 0 finding(s)".to_owned()), ..GateResult::new("ward", GateStatus::Passed) };
        let skipped = ["a.min.js", "vendor/b.js", "third_party/c.py"].map(|path| SkippedFile::new(path, if path.ends_with(".min.js") { "minified" } else { "vendored" }));
        let result = with_files(passed, FileCounts { analysed: 1, from_cache: 0 }, skipped.to_vec());
        assert_eq!(result.summary.as_deref(), Some("2 rule(s), 0 finding(s), 1 file(s) analysed, 0 read from the cache, 3 skipped (1 minified, 2 vendored)"));
    }

    fn finding(rule: &str, severity: AnalysisSeverity, file: &str, line: usize) -> AnalysisFinding {
        let detail = FindingDetail { rule_id: rule.to_owned(), severity, message: "msg".to_owned() };
        AnalysisFinding::new(detail, Some(file.to_owned()), Some((line, 2))).expect("finding")
    }

    fn rule(id: &str, category: &str) -> RuleDefinition {
        let body = "check = \"x\"";
        let definition = RuleDefinition::new(id, [AnalysisLanguage::Python], RuleCapability::Syntax, AnalysisSeverity::Error, body).expect("rule");
        definition.with_metadata(category, Vec::<ward_analysis_engine::domain::rule::RulePreset>::new(), Vec::new())
    }

    fn run(findings: Vec<AnalysisFinding>) -> RuleRunResult {
        RuleRunResult::new(findings, Vec::new(), Vec::new())
    }

    #[test]
    fn the_test_code_mark_of_an_analysis_finding_reaches_the_gate_finding_and_its_scope() {
        let rules = [rule("ward:python/a", "naming")];
        let marked = finding("ward:python/a", AnalysisSeverity::Error, "src/lib.py", 1).with_test_code(true);
        let plain = finding("ward:python/a", AnalysisSeverity::Error, "src/lib.py", 2);
        let result = result("ward", &run(vec![marked, plain]), &rules);
        let scopes: Vec<_> = result.findings.items().iter().map(|f| f.scope()).collect();
        assert_eq!(scopes, [crate::domain::finding::FindingScope::Test, crate::domain::finding::FindingScope::Production]);
    }

    #[test]
    fn findings_become_a_failed_gate_with_counts_sections_and_a_summary() {
        let rules = [rule("ward:python/a", "naming"), rule("ward:python/b", "style"), rule("ward:python/c", "")];
        let found = run(vec![
            finding("ward:python/a", AnalysisSeverity::Error, "x.py", 1),
            finding("ward:python/b", AnalysisSeverity::Warning, "x.py", 2),
        ]);
        let result = result("ward", &found, &rules);
        assert_eq!((result.status, result.errors, result.warnings), (GateStatus::Failed, Some(1), Some(1)));
        assert_eq!(result.summary.as_deref(), Some("3 rule(s), 2 finding(s)"));
        let sections: Vec<(&str, u32, u32)> = result.sections.iter().map(|s| (s.name.as_str(), s.errors, s.warnings)).collect();
        assert_eq!(sections, [("naming", 1, 0), ("other", 0, 0), ("style", 0, 1)]);
        assert_eq!(result.findings.visible(crate::domain::finding::SeverityThreshold::Info).items.len(), 2);
    }

    #[test]
    fn a_low_confidence_error_finding_never_fails_the_gate_and_is_not_counted() {
        let rules = [rule("ward:python/a", "naming")];
        let guess = finding("ward:python/a", AnalysisSeverity::Error, "x.py", 1).with_certainty(Certainty::Low);
        let result = result("ward", &run(vec![guess]), &rules);
        assert_eq!((result.status, result.errors, result.warnings), (GateStatus::Passed, Some(0), Some(0)));
        assert_eq!(result.summary.as_deref(), Some("1 rule(s), 0 finding(s)"));
        assert_eq!((result.sections[0].errors, result.findings.low().count(), result.findings.confident().count()), (0, 1, 0));
        assert_eq!(result.findings.items()[0].certainty, Certainty::Low);
    }

    #[test]
    fn fail_on_decides_whether_confident_warnings_fail_the_gate() {
        let rules = [rule("ward:python/a", "naming")];
        let status = |findings: Vec<AnalysisFinding>, fail_on| with_fail_on(result("ward", &run(findings), &rules), fail_on).status;
        let warning = || finding("ward:python/a", AnalysisSeverity::Warning, "x.py", 1);
        let error = || finding("ward:python/a", AnalysisSeverity::Error, "x.py", 2);
        assert_eq!(status(vec![warning()], FailOn::Error), GateStatus::Passed);
        assert_eq!(status(vec![warning()], FailOn::Warning), GateStatus::Failed);
        assert_eq!(status(vec![warning().with_certainty(Certainty::Low)], FailOn::Warning), GateStatus::Passed);
        assert_eq!(status(Vec::new(), FailOn::Warning), GateStatus::Passed);
        assert_eq!((status(vec![error()], FailOn::Error), status(vec![error()], FailOn::Warning)), (GateStatus::Failed, GateStatus::Failed));
        let broken = RuleRunResult::new(vec![warning()], vec![RuleExecutionError { rule_id: None, path: None, reason: "x".to_owned() }], Vec::new());
        assert_eq!(with_fail_on(result("ward", &broken, &rules), FailOn::Warning).status, GateStatus::ExecutionError);
    }

    #[test]
    fn a_run_without_findings_passes_and_files_without_analysis_are_counted_apart() {
        let rules = [rule("ward:python/a", "naming")];
        assert_eq!(result("ward", &run(Vec::new()), &rules).status, GateStatus::Passed);
        let syntax = run(vec![
            finding("syntax", AnalysisSeverity::Error, "bad.py", 1),
            finding("syntax", AnalysisSeverity::Error, "bad.py", 3),
            finding("syntax", AnalysisSeverity::Error, "worse.py", 1),
        ]);
        let result = result("ward", &syntax, &rules);
        assert_eq!(result.summary.as_deref(), Some("1 rule(s), 0 finding(s), 2 file(s) without analysis"));
        assert_eq!(result.status, GateStatus::Failed);
    }

    #[test]
    fn an_execution_error_outranks_everything_and_names_the_unit_and_the_rule() {
        let errors = vec![
            RuleExecutionError { rule_id: Some("ward:python/a".to_owned()), path: Some("x.py".to_owned()), reason: "boom".to_owned() },
            RuleExecutionError { rule_id: Some("ward:python/b".to_owned()), path: None, reason: "could not be compiled".to_owned() },
        ];
        let not_run = vec![RuleNotRun { rule_id: "ward:python/c".to_owned(), missing: RuleCapability::Cfg }];
        let failed = RuleRunResult::new(vec![finding("ward:python/a", AnalysisSeverity::Error, "x.py", 1)], errors, not_run);
        let result = result("ward", &failed, &[]);
        assert_eq!(result.status, GateStatus::ExecutionError);
        assert_eq!(result.summary.as_deref(), Some("2 analysis error(s)"));
        assert_eq!(result.stderr, "x.py ward:python/a: boom\nward:python/b: could not be compiled\nward:python/c not run: its frontend lacks CFG");
    }

    #[test]
    fn a_rule_that_cannot_run_is_unavailable_never_a_pass() {
        let rules = [rule("ward:python/t", "types")];
        let skipped = RuleRunResult::new(Vec::new(), Vec::new(), vec![RuleNotRun { rule_id: "ward:python/t".to_owned(), missing: RuleCapability::Types }]);
        let result = result("ward", &skipped, &rules);
        assert_eq!(result.status, GateStatus::Unavailable);
        assert_eq!(result.summary.as_deref(), Some("1 rule(s) not run"));
        assert_eq!(result.stderr, "ward:python/t not run: no native type resolver is registered for PYTHON yet");
    }

    #[test]
    fn a_finding_keeps_its_flow_path_confidence_and_help_link() {
        let step = FlowStep { span: Span::new(1, 3, 1, 4, 2, 3).expect("span"), message: "source".to_owned(), file: None };
        let other = FlowStep { span: Span::new(2, 1, 2, 2, 5, 6).expect("span"), message: "sink".to_owned(), file: Some("lib.py".to_owned()) };
        let flow = finding("ward:python/a", AnalysisSeverity::Note, "x.py", 4)
            .with_help_uri("https://help")
            .with_flow(vec![step, other], Some(Confidence::Possible), vec!["assumed".to_owned()]);
        let mapped = to_finding(&flow);
        assert_eq!(mapped.severity, FindingSeverity::Note);
        assert_eq!((mapped.help_uri.as_deref(), mapped.flow_confidence.as_deref()), (Some("https://help"), Some("possible")));
        assert_eq!(mapped.path[0], FindingStep { file: "x.py".to_owned(), line: 1, column: 3, message: "source".to_owned() });
        assert_eq!(mapped.path[1].file, "lib.py");
        assert_eq!(mapped.assumptions, ["assumed"]);
    }

    #[test]
    fn a_configuration_error_lists_every_problem() {
        let result = configuration_error("ward", &["a".to_owned(), "b".to_owned()]);
        assert_eq!((result.status, result.summary.as_deref(), result.stderr.as_str()), (GateStatus::ExecutionError, Some("2 rule configuration error(s)"), "a\nb"));
    }
}
