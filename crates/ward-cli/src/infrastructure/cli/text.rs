//! The text report of `ward check`: a header, one line per gate as it finishes, then the tally and
//! the output of every gate that did not pass.

use crate::domain::finding::{Finding, FindingScope, GateSection};
use crate::domain::gate::{CheckReport, GateResult, GateStatus, OutputVisibility, SkippedFile};
use crate::domain::{minified, oversize};
use crate::domain::finding::SeverityThreshold;
use crate::domain::learning::LearningOutcome;
use crate::domain::gate_definitions;

/// Output lines kept per stream.
const OUTPUT_TAIL_LINES: usize = 40;
/// Files listed per gate under "not analysed"; the JSON report lists them all.
const SKIPPED_LISTED: usize = 20;
const DASH: &str = " — ";

pub fn header(version: &str) -> String {
    format!("Ward {version}\n\n")
}

/// One line per section when a gate that passed or failed checked several things, otherwise the
/// single line of the gate.
pub fn gate_lines(result: &GateResult) -> String {
    let ran = matches!(result.status, GateStatus::Passed | GateStatus::Failed);
    if !ran || result.sections.is_empty() {
        return gate_line(result);
    }
    let gate = gate_definitions::display_name(&result.name);
    result.sections.iter().map(|section| section_line(&gate, section)).collect::<Vec<_>>().join("\n")
}

fn section_line(gate: &str, section: &GateSection) -> String {
    let marker = if section.errors > 0 { "✗" } else { "✓" };
    let line = format!("{marker} {gate} · {}", section.name);
    if section.errors > 0 {
        format!("{line}{DASH}{}", count(section.errors, "error"))
    } else if section.warnings > 0 {
        format!("{line}{DASH}{}", count(section.warnings, "warning"))
    } else {
        line
    }
}

fn count(number: u32, noun: &str) -> String {
    format!("{number} {noun}{}", if number == 1 { "" } else { "s" })
}

pub fn gate_line(result: &GateResult) -> String {
    let marker = match result.status {
        GateStatus::Passed => "✓",
        GateStatus::Skipped => "–",
        _ => "✗",
    };
    format!("{marker} {}{}", gate_definitions::display_name(&result.name), suffix(result))
}

fn suffix(result: &GateResult) -> String {
    match result.status {
        GateStatus::Unavailable => format!("{DASH}unavailable"),
        GateStatus::ExecutionError => format!("{DASH}error"),
        GateStatus::Skipped => result.summary.as_ref().map_or_else(String::new, |summary| format!("{DASH}{summary}")),
        _ => finished(result),
    }
}

/// The vulnerability checks name their databases in every finished line.
fn finished(result: &GateResult) -> String {
    if let (true, Some(summary)) = (matches!(result.gate_type.as_str(), "vulnerabilities" | "dependency-trust"), &result.summary) {
        return format!("{DASH}{summary}");
    }
    match (result.status, result.errors) {
        (GateStatus::Failed, Some(errors)) => format!("{DASH}{errors} errors"),
        _ => String::new(),
    }
}

/// The status, the tally and the details of every gate that ran and did not pass.
/// The closing summary; `learning` adds the repeated failures `--learn-after` found.
pub fn summary(report: &CheckReport, threshold: SeverityThreshold, show_low: bool, learning: Option<&LearningOutcome>) -> String {
    let mut text = format!(
        "\nQuality Gate: {}\n{}\n",
        report.status_name(),
        tally(report)
    );
    for result in &report.results {
        if let Some(files) = result.files {
            text.push_str(&format!("{}: {}\n", gate_definitions::display_name(&result.name), files.describe(&result.skipped_files)));
        }
    }
    text.push_str(&scope_counts(report));
    report.results.iter().for_each(|result| text.push_str(&rule_summary(result)));
    if let Some(prompts) = learning.map(|outcome| &outcome.prompts).filter(|prompts| !prompts.is_empty()) {
        text.push_str("\nLearning\n");
        prompts.iter().for_each(|prompt| text.push_str(&format!("• {} ({} occurrences): {}\n", gate_definitions::display_name(&prompt.gate), prompt.occurrences, prompt.instruction())));
    }
    for result in report.results.iter().filter(|r| !matches!(r.status, GateStatus::Passed | GateStatus::Skipped)) {
        text.push_str(&failure(result, threshold));
    }
    report.results.iter().filter(|r| !r.suppressed.is_empty()).for_each(|result| text.push_str(&suppressed(result)));
    report.results.iter().filter(|r| !r.skipped_files.is_empty()).for_each(|result| text.push_str(&skipped(result)));
    text.push_str(&low_confidence(report, show_low));
    text
}

/// Rules listed per gate in the text report; the JSON report lists them all.
const RULES_LISTED: usize = 20;

/// The rules of a gate with the most findings: `  120  ward:java/final-parameters (style)`.
fn rule_summary(result: &GateResult) -> String {
    if result.rules.is_empty() {
        return String::new();
    }
    let mut text = format!("\n{}: findings by rule\n", gate_definitions::display_name(&result.name));
    for rule in result.rules.iter().take(RULES_LISTED) {
        text.push_str(&format!("{:>7}  {} ({})\n", rule.count, rule.rule, rule.category));
    }
    if result.rules.len() > RULES_LISTED {
        text.push_str(&format!("        ... {} more rule(s); --format json lists them all\n", result.rules.len() - RULES_LISTED));
    }
    text
}

/// One line that counts the findings per scope, so the production ones stand out; nothing when
/// there is no finding.
fn scope_counts(report: &CheckReport) -> String {
    let confident: Vec<&Finding> = report.results.iter().flat_map(|result| result.findings.confident()).collect();
    if confident.is_empty() {
        return String::new();
    }
    let in_scope = |wanted: FindingScope| confident.iter().filter(|finding| finding.scope() == wanted).count();
    format!("Findings: {} {} · {} {}\n", in_scope(FindingScope::Production), FindingScope::Production.label(), in_scope(FindingScope::Test), FindingScope::Test.label())
}

/// One line that counts the findings of low confidence of every gate, or with `show` the
/// findings themselves. Nothing when there is none.
fn low_confidence(report: &CheckReport, show: bool) -> String {
    let low: Vec<&Finding> = report.results.iter().flat_map(|result| result.findings.low()).collect();
    if low.is_empty() {
        return String::new();
    }
    let noun = if low.len() == 1 { "finding" } else { "findings" };
    if !show {
        return format!("\n{} {noun} with low confidence; --show-low-confidence to list them\n", low.len());
    }
    let lines: String = low.iter().map(|finding| format!("{}\n", finding_line(finding))).collect();
    format!("\n{} {noun} with low confidence (they never fail a gate):\n{lines}", low.len())
}

/// The findings the project suppressed itself, one per line with its reason; they never fail the gate.
fn suppressed(result: &GateResult) -> String {
    let mut lines: Vec<String> = result.suppressed.iter().take(SKIPPED_LISTED).map(|item| {
        let reason = item.reason.as_ref().map_or_else(String::new, |reason| format!(" — {reason}"));
        format!("•{}{reason} ({})\n", finding_line(&item.finding).trim_start().trim_start_matches(item.finding.severity.label()), item.by)
    }).collect();
    if result.suppressed.len() > SKIPPED_LISTED {
        lines.push(format!("• … {} more\n", result.suppressed.len() - SKIPPED_LISTED));
    }
    format!("\n{}: suppressed by the project ({})\n{}", gate_definitions::display_name(&result.name), result.suppressed.len(), lines.concat())
}

/// The files a gate left out, one per line with its reason.
fn skipped(result: &GateResult) -> String {
    let mut lines: Vec<String> = result.skipped_files.iter().take(SKIPPED_LISTED).map(|file| format!("• {} ({})\n", file.path, why(file))).collect();
    if result.skipped_files.len() > SKIPPED_LISTED {
        lines.push(format!("• … {} more\n", result.skipped_files.len() - SKIPPED_LISTED));
    }
    let nameable = |reason: &str| reason == minified::MINIFIED || reason == minified::VENDORED;
    let route = match result.skipped_files.iter().find(|file| nameable(file.reason)) {
        Some(file) => format!("To analyse one, name it: ward check --gate {} --path {}\n", result.name, file.path),
        None => String::new(),
    };
    format!("\n{}: not analysed\n{}{route}", gate_definitions::display_name(&result.name), lines.concat())
}

/// The reason of a skipped file, with its size and the limit when it was left out for its size, or
/// the node limit it went over when it was left out for its work.
fn why(file: &SkippedFile) -> String {
    match (file.bytes, file.nodes_limit) {
        (Some(bytes), _) => format!("{}: {}", file.reason, oversize::describe(bytes)),
        (None, Some(limit)) => format!("{}: {}", file.reason, oversize::describe_nodes(limit)),
        (None, None) => file.reason.to_owned(),
    }
}

fn tally(report: &CheckReport) -> String {
    let tally = format!("{} passed · {} failed · {} skipped", report.count(GateStatus::Passed), report.failed_count(), report.count(GateStatus::Skipped));
    match (report.total_errors(), report.total_warnings()) {
        (None, None) => tally,
        (errors, warnings) => format!("{tally} ({} errors · {} warnings)", errors.unwrap_or(0), warnings.unwrap_or(0)),
    }
}

fn failure(result: &GateResult, threshold: SeverityThreshold) -> String {
    let mut text = format!("\nCommand:\n{}\n", result.command.join(" "));
    if let Some(prerequisite) = &result.prerequisite {
        text.push_str(&prerequisite.remediation);
        text.push('\n');
    }
    let visible = result.visible_findings(threshold);
    let visibility = OutputVisibility::of(result, threshold);
    if matches!(visibility, OutputVisibility::Findings | OutputVisibility::Full) {
        for finding in &visible.items {
            text.push_str(&format!("{}\n", finding_line(finding)));
        }
        if visible.truncated {
            text.push_str(&format!("  … {} more\n", visible.total - visible.hidden - visible.items.len()));
        }
    }
    if visible.hidden > 0 {
        text.push_str(&format!("  ({} below --severity {}; --severity info shows them)\n", visible.hidden, threshold.id()));
    }
    if matches!(visibility, OutputVisibility::Tail | OutputVisibility::Full) {
        text.push_str(&tail("stdout", &result.stdout));
        text.push_str(&tail("stderr", &result.stderr));
    }
    text
}

fn finding_line(finding: &Finding) -> String {
    let location = match (&finding.file, finding.line, finding.column) {
        (None, _, _) => String::new(),
        (Some(file), None, _) => format!("{file} "),
        (Some(file), Some(line), None) => format!("{file}:{line} "),
        (Some(file), Some(line), Some(column)) => format!("{file}:{line}:{column} "),
    };
    format!("  {} {location}{} {}", finding.severity.label(), finding.rule_id, finding.message)
}

fn tail(label: &str, output: &str) -> String {
    if output.trim().is_empty() {
        return String::new();
    }
    let lines: Vec<&str> = output.trim_end().lines().collect();
    let from = lines.len().saturating_sub(OUTPUT_TAIL_LINES);
    let kept = &lines[from..];
    let mut text = format!("\nLast {} lines of {label}:\n", kept.len());
    for line in kept {
        text.push_str(line);
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::finding::{FindingSeverity, GateFindings};
    use crate::domain::gate::Prerequisite;
    use crate::domain::project::{BuildTool, Framework, Language, Project};
    use std::path::PathBuf;

    fn report(results: Vec<GateResult>) -> CheckReport {
        CheckReport::new(Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None), results)
    }

    #[test]
    fn a_gate_line_has_a_marker_the_tool_name_and_the_reason_when_there_is_one() {
        let skipped = GateResult { summary: Some("Disabled by configuration".to_owned()), ..GateResult::new("off", GateStatus::Skipped) };
        assert_eq!(gate_line(&GateResult::new("cargo-test", GateStatus::Passed)), "✓ Cargo tests");
        assert_eq!(gate_line(&GateResult::new("x", GateStatus::Failed)), "✗ x");
        assert_eq!(gate_line(&skipped), "– off — Disabled by configuration");
        assert_eq!(gate_line(&GateResult::new("off", GateStatus::Skipped)), "– off");
        assert_eq!(gate_line(&GateResult::new("x", GateStatus::Unavailable)), "✗ x — unavailable");
        assert_eq!(gate_line(&GateResult::new("x", GateStatus::ExecutionError)), "✗ x — error");
    }

    #[test]
    fn low_confidence_findings_get_one_summary_line_and_are_listed_with_the_flag() {
        let low = Finding { certainty: crate::domain::finding::Certainty::Low, ..finding(FindingSeverity::Error, Some("a.py"), Some(3), None) };
        let passed = GateResult { findings: GateFindings::of(vec![low.clone(), low]), ..GateResult::new("ward", GateStatus::Passed) };
        let without = summary(&report(vec![passed.clone()]), SeverityThreshold::Warning, false, None);
        assert!(without.ends_with("\n2 findings with low confidence; --show-low-confidence to list them\n"), "{without}");
        assert!(!without.contains("a.py:3"), "{without}");
        let with = summary(&report(vec![passed]), SeverityThreshold::Warning, true, None);
        assert!(with.contains("2 findings with low confidence (they never fail a gate):\n  error a.py:3 ward:python/x msg\n"), "{with}");
        let none = summary(&report(vec![GateResult::new("ward", GateStatus::Passed)]), SeverityThreshold::Warning, false, None);
        assert!(!none.contains("low confidence"), "{none}");
    }

    #[test]
    fn the_summary_lists_the_findings_the_project_suppressed_with_their_reason() {
        let item = |reason: Option<&str>| crate::domain::finding::SuppressedFinding { finding: finding(FindingSeverity::Error, Some("src/a.js"), Some(3), Some(1)), by: "eslint-disable-next-line".to_owned(), reason: reason.map(str::to_owned) };
        let passed = GateResult { suppressed: vec![item(Some("reviewed")), item(None)], ..GateResult::new("ward", GateStatus::Passed) };
        let text = summary(&report(vec![passed]), SeverityThreshold::Warning, false, None);
        assert!(text.ends_with(": suppressed by the project (2)\n• src/a.js:3:1 ward:python/x msg — reviewed (eslint-disable-next-line)\n• src/a.js:3:1 ward:python/x msg (eslint-disable-next-line)\n"), "{text}");
    }

    #[test]
    fn the_summary_counts_the_findings_per_scope() {
        let failed = GateResult {
            findings: GateFindings::of(vec![finding(FindingSeverity::Error, Some("src/a.js"), Some(1), None), finding(FindingSeverity::Error, Some("tests/a.test.js"), Some(1), None), finding(FindingSeverity::Warning, None, None, None)]),
            ..GateResult::new("ward", GateStatus::Failed)
        };
        let text = summary(&report(vec![failed]), SeverityThreshold::Warning, false, None);
        assert!(text.contains("\nFindings: 2 production · 1 test\n"), "{text}");
        let none = summary(&report(vec![GateResult::new("ward", GateStatus::Passed)]), SeverityThreshold::Warning, false, None);
        assert!(!none.contains("Findings:"), "{none}");
    }

    #[test]
    fn a_file_over_the_work_limit_is_listed_with_the_limit() {
        let skipped = vec![SkippedFile::too_complex("gen/Dense.py", 1_000_000)];
        let passed = GateResult { skipped_files: skipped, ..GateResult::new("ward", GateStatus::Passed) };
        let text = summary(&report(vec![passed]), SeverityThreshold::Warning, false, None);
        assert!(text.contains("• gen/Dense.py (too-complex: over the limit of 1000000 syntax nodes)\n"), "{text}");
    }

    #[test]
    fn a_long_list_of_skipped_files_is_cut() {
        let files = (0..25).map(|i| SkippedFile::new(&format!("vendor/{i}.js"), "vendored")).collect();
        let text = summary(&report(vec![GateResult { skipped_files: files, ..GateResult::new("ward", GateStatus::Passed) }]), SeverityThreshold::Warning, false, None);
        assert!(text.contains("• vendor/19.js (vendored)\n• … 5 more\n"), "{text}");
        assert!(!text.contains("vendor/20.js"), "{text}");
    }

    #[test]
    fn the_summary_lists_the_files_a_gate_did_not_analyse() {
        let skipped = vec![SkippedFile::minified("dist/app.min.js"), SkippedFile::too_large("gen/Big.java", 5_000_000)];
        let files = Some(crate::domain::gate::FileCounts { analysed: 3, from_cache: 4 });
        let passed = GateResult { skipped_files: skipped, files, ..GateResult::new("ward", GateStatus::Passed) };
        let text = summary(&report(vec![passed]), SeverityThreshold::Warning, false, None);
        assert!(text.contains("\nward: 3 file(s) analysed, 4 read from the cache, 2 skipped (1 minified, 1 over the size limit)\n"), "{text}");
        assert!(
            text.ends_with(": not analysed\n• dist/app.min.js (minified)\n• gen/Big.java (too-large: 5000000 bytes, over the limit of 1048576 bytes)\nTo analyse one, name it: ward check --gate ward --path dist/app.min.js\n"),
            "{text}"
        );
    }

    fn finding(severity: FindingSeverity, file: Option<&str>, line: Option<u32>, column: Option<u32>) -> Finding {
        Finding {
            tool: "ward".to_owned(),
            rule_id: "ward:python/x".to_owned(),
            severity,
            message: "msg".to_owned(),
            file: file.map(str::to_owned),
            line,
            column,
            help_uri: None,
            path: Vec::new(),
            flow_confidence: None, certainty: crate::domain::finding::Certainty::High, test_code: false,
            assumptions: Vec::new(),
        }
    }

    #[test]
    fn a_finding_line_shows_as_much_of_the_location_as_the_finding_has() {
        let line = |file, line, column| finding_line(&finding(FindingSeverity::Warning, file, line, column));
        assert_eq!(line(Some("a.py"), Some(3), Some(5)), "  warning a.py:3:5 ward:python/x msg");
        assert_eq!(line(Some("a.py"), Some(3), None), "  warning a.py:3 ward:python/x msg");
        assert_eq!(line(Some("a.py"), None, Some(5)), "  warning a.py ward:python/x msg");
        assert_eq!(line(None, Some(3), None), "  warning ward:python/x msg");
    }

    #[test]
    fn a_gate_with_sections_has_one_line_per_section_and_the_others_one_line() {
        let sections = vec![
            GateSection { name: "naming".to_owned(), errors: 2, warnings: 0 },
            GateSection { name: "style".to_owned(), errors: 0, warnings: 1 },
            GateSection { name: "design".to_owned(), errors: 1, warnings: 0 },
            GateSection { name: "clean".to_owned(), errors: 0, warnings: 0 },
        ];
        let failed = GateResult { sections: sections.clone(), ..GateResult::new("ward", GateStatus::Failed) };
        assert_eq!(
            gate_lines(&failed),
            "✗ ward · naming — 2 errors\n✓ ward · style — 1 warning\n✗ ward · design — 1 error\n✓ ward · clean"
        );
        let errored = GateResult { sections, errors: Some(3), ..GateResult::new("ward", GateStatus::ExecutionError) };
        assert_eq!(gate_lines(&errored), "✗ ward — error");
        assert_eq!(gate_lines(&GateResult::new("ward", GateStatus::Passed)), "✓ ward");
    }

    #[test]
    fn learning_prompts_follow_the_tally() {
        let prompt = crate::domain::learning::LearningPrompt { key: "ruff:E501".to_owned(), gate: "ruff".to_owned(), rule: "E501".to_owned(), occurrences: 3, summary: "long".to_owned() };
        let outcome = LearningOutcome { prompts: vec![prompt.clone()], ..LearningOutcome::default() };
        let text = summary(&report(vec![GateResult::new("ok", GateStatus::Passed)]), SeverityThreshold::Warning, false, Some(&outcome));
        assert!(text.ends_with(&format!("skipped\n\nLearning\n• {} (3 occurrences): {}\n", gate_definitions::display_name("ruff"), prompt.instruction())), "{text}");
    }

    #[test]
    fn a_failed_gate_names_its_error_count_and_the_tally_adds_the_counts_of_all_gates() {
        let counted = GateResult { errors: Some(2), warnings: Some(1), ..GateResult::new("fmt", GateStatus::Failed) };
        assert_eq!(gate_line(&counted), "✗ fmt — 2 errors");
        let vulnerabilities = GateResult { summary: Some("db of today".to_owned()), ..GateResult::new("v", GateStatus::Passed).with_type("vulnerabilities") };
        assert_eq!(gate_line(&vulnerabilities), "✓ v — db of today");
        let text = summary(&report(vec![counted, GateResult::new("ok", GateStatus::Passed)]), SeverityThreshold::Warning, false, None);
        assert!(text.contains("1 passed · 1 failed · 0 skipped (2 errors · 1 warnings)\n"), "{text}");
    }

    #[test]
    fn a_failure_lists_its_findings_the_overflow_and_what_the_threshold_hides() {
        let mut items: Vec<Finding> = (1..=3).map(|n| finding(FindingSeverity::Error, Some("a.py"), Some(n), Some(1))).collect();
        items.push(finding(FindingSeverity::Note, Some("a.py"), Some(9), Some(1)));
        let failed = GateResult { findings: GateFindings::of(items).with_limit(2), ..GateResult::new("ward", GateStatus::Failed) };
        let text = summary(&report(vec![failed]), SeverityThreshold::Warning, false, None);
        let expected = "\nCommand:\n\n  error a.py:1:1 ward:python/x msg\n  error a.py:2:1 ward:python/x msg\n  … 1 more\n  (1 below --severity warning; --severity info shows them)\n";
        assert!(text.ends_with(expected), "{text}");
    }

    #[test]
    fn the_summary_tallies_and_shows_the_command_the_remediation_and_the_output_of_a_failure() {
        let failed = GateResult {
            command: vec!["tool".to_owned(), "--x".to_owned()],
            stdout: "a\nb\n".to_owned(),
            stderr: "  \n".to_owned(),
            prerequisite: Some(Prerequisite { executable: "tool".to_owned(), remediation: "Install tool.".to_owned() }),
            ..GateResult::new("g", GateStatus::Failed)
        };
        let text = summary(&report(vec![GateResult::new("ok", GateStatus::Passed), failed]), SeverityThreshold::Warning, false, None);
        assert_eq!(
            text,
            "\nQuality Gate: FAILED\n1 passed · 1 failed · 0 skipped\n\nCommand:\ntool --x\nInstall tool.\n\nLast 2 lines of stdout:\na\nb\n"
        );
    }

    #[test]
    fn only_the_last_forty_lines_are_shown() {
        let many: String = (1..=45).map(|n| format!("{n}\n")).collect();
        let text = tail("stdout", &many);
        assert!(text.starts_with("\nLast 40 lines of stdout:\n6\n"));
        assert!(text.ends_with("45\n"));
        assert_eq!(tail("stderr", " \n"), "");
    }

    #[test]
    fn a_passing_report_has_no_details_and_the_header_names_the_version() {
        let text = summary(&report(vec![GateResult::new("ok", GateStatus::Passed)]), SeverityThreshold::Info, false, None);
        assert_eq!(text, "\nQuality Gate: PASSED\n1 passed · 0 failed · 0 skipped\n");
        assert_eq!(header("1.2.3"), "Ward 1.2.3\n\n");
    }
}
