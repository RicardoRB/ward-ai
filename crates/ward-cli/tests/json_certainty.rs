//! #1330: every finding of the JSON report has a `certainty`, `findingsLow` is always present, and
//! the counts add up to the list, with or without a limit on the listed findings.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "support/copy_tree.rs"]
mod copy_tree;
use copy_tree::copy_tree;

/// The C# solution fixture with a `ward` check that runs `rules`, and the violating fixture of
/// each rule in its own file; removed when dropped.
struct Project(PathBuf);

impl Project {
    fn with_rules(rules: [&str; 2]) -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
        let dir = std::env::temp_dir().join(format!("ward-json-certainty-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        copy_tree(&tests.join("fixtures/detect/dotnet-sln"), &dir);
        let write = |path: &str, text: &str| fs::write(dir.join(path), text).expect("write");
        write("ward.toml", "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n");
        let include = rules.map(|rule| format!("\"csharp.{rule}\"")).join(", ");
        write("ward-rules.toml", &format!("version = 1\n\n[select]\npreset = \"none\"\ninclude = [{include}]\n"));
        for (file, rule) in ["Orders.cs", "Fields.cs"].into_iter().zip(rules) {
            let fixture = tests.join("../../../testdata/rules/csharp").join(rule).join("violating.cs");
            write(&format!("src/A/{file}"), &fs::read_to_string(fixture).expect("C# rule fixture"));
        }
        Project(dir)
    }

    /// The first check of `ward check --format json <args>`, after the exit code was `exit`.
    fn check(&self, args: &[&str], exit: i32) -> serde_json::Value {
        let out = Command::new(env!("CARGO_BIN_EXE_ward")).args(["check", "--format", "json"]).args(args).current_dir(&self.0).env_remove("WARD_JOBS").output().expect("run ward");
        assert_eq!(out.status.code(), Some(exit), "{}", String::from_utf8_lossy(&out.stderr));
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON report");
        report["checks"][0].clone()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

/// A project whose rules find 7 high-certainty and 2 low-certainty findings.
fn project_with_low_findings() -> Project {
    Project::with_rules(["sql-string-formatting", "field-not-private"])
}

/// How many findings of `certainty` the check lists.
fn listed(check: &serde_json::Value, certainty: &str) -> u64 {
    check["findings"].as_array().expect("findings").iter().filter(|finding| finding["certainty"] == certainty).count() as u64
}

#[test]
fn every_json_finding_has_a_certainty_and_the_summary_counts_add_up_to_the_list() {
    let check = project_with_low_findings().check(&["--max-findings", "all"], 0);
    let findings = check["findings"].as_array().expect("findings");
    assert!(findings.iter().all(|finding| matches!(finding["certainty"].as_str(), Some("high" | "low"))), "{check}");
    assert_eq!((listed(&check, "high"), listed(&check, "low")), (7, 2), "{check}");
    assert_eq!((check["findingsTotal"].as_u64(), check["findingsLow"].as_u64(), check["findingsTruncated"].as_bool()), (Some(7), Some(2), Some(false)), "{check}");
    let counted = check["findingsTotal"].as_u64().unwrap() - check["findingsHidden"].as_u64().unwrap() + check["findingsLow"].as_u64().unwrap();
    assert_eq!(counted, findings.len() as u64, "{check}");
}

#[test]
fn the_low_findings_stay_listed_and_counted_when_the_limit_cuts_the_others() {
    let check = project_with_low_findings().check(&["--max-findings", "2"], 0);
    assert_eq!((listed(&check, "high"), listed(&check, "low")), (2, 2), "{check}");
    assert_eq!((check["findingsTotal"].as_u64(), check["findingsLow"].as_u64(), check["findingsTruncated"].as_bool()), (Some(7), Some(2), Some(true)), "{check}");
    let left_out = check["findingsTotal"].as_u64().unwrap() - check["findingsHidden"].as_u64().unwrap() - listed(&check, "high");
    assert_eq!(left_out + check["findings"].as_array().expect("findings").len() as u64 - listed(&check, "low"), 7, "{check}");
}

#[test]
fn a_check_without_low_findings_counts_zero_and_marks_every_finding_high() {
    let check = Project::with_rules(["sql-injection", "field-not-private"]).check(&["--max-findings", "all"], 1);
    assert_eq!(check["findingsLow"].as_u64(), Some(0), "{check}");
    assert_eq!(listed(&check, "high"), check["findings"].as_array().expect("findings").len() as u64, "{check}");
}
