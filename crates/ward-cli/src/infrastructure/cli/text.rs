//! The text report of `ward check`: a header, one line per gate as it finishes, then the tally and
//! the output of every gate that did not pass.

use crate::domain::gate::{CheckReport, GateResult, GateStatus, OutputVisibility, SeverityThreshold};
use crate::domain::gate_definitions;

/// Output lines kept per stream.
const OUTPUT_TAIL_LINES: usize = 40;
const DASH: &str = " — ";

pub fn header(version: &str) -> String {
    format!("Ward {version}\n\n")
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
        _ => String::new(),
    }
}

/// The status, the tally and the details of every gate that ran and did not pass.
pub fn summary(report: &CheckReport, threshold: SeverityThreshold) -> String {
    let mut text = format!(
        "\nQuality Gate: {}\n{} passed · {} failed · {} skipped\n",
        report.status_name(),
        report.count(GateStatus::Passed),
        report.failed_count(),
        report.count(GateStatus::Skipped)
    );
    for result in report.results.iter().filter(|r| !matches!(r.status, GateStatus::Passed | GateStatus::Skipped)) {
        text.push_str(&failure(result, threshold));
    }
    text
}

fn failure(result: &GateResult, threshold: SeverityThreshold) -> String {
    let mut text = format!("\nCommand:\n{}\n", result.command.join(" "));
    if let Some(prerequisite) = &result.prerequisite {
        text.push_str(&prerequisite.remediation);
        text.push('\n');
    }
    if OutputVisibility::of(result, threshold) != OutputVisibility::None {
        text.push_str(&tail("stdout", &result.stdout));
        text.push_str(&tail("stderr", &result.stderr));
    }
    text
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
    use crate::domain::gate::Prerequisite;
    use crate::domain::project::{BuildTool, Framework, Language, Project};
    use std::path::PathBuf;

    fn report(results: Vec<GateResult>) -> CheckReport {
        CheckReport::new(Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None), results)
    }

    #[test]
    fn a_gate_line_has_a_marker_the_tool_name_and_the_reason_when_there_is_one() {
        let skipped = GateResult { summary: Some("Disabled by configuration".to_owned()), ..GateResult::new("off", GateStatus::Skipped) };
        assert_eq!(gate_line(&GateResult::new("cargo-clippy", GateStatus::Passed)), "✓ Clippy");
        assert_eq!(gate_line(&GateResult::new("x", GateStatus::Failed)), "✗ x");
        assert_eq!(gate_line(&skipped), "– off — Disabled by configuration");
        assert_eq!(gate_line(&GateResult::new("off", GateStatus::Skipped)), "– off");
        assert_eq!(gate_line(&GateResult::new("x", GateStatus::Unavailable)), "✗ x — unavailable");
        assert_eq!(gate_line(&GateResult::new("x", GateStatus::ExecutionError)), "✗ x — error");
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
        let text = summary(&report(vec![GateResult::new("ok", GateStatus::Passed), failed]), SeverityThreshold::Warning);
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
        let text = summary(&report(vec![GateResult::new("ok", GateStatus::Passed)]), SeverityThreshold::Info);
        assert_eq!(text, "\nQuality Gate: PASSED\n1 passed · 0 failed · 0 skipped\n");
        assert_eq!(header("1.2.3"), "Ward 1.2.3\n\n");
    }
}
