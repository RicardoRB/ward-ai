//! #1336: the numbers of a `ward` check in JSON add up. `findingsTotal` counts the findings of high
//! certainty (the `syntax` findings of a file Ward cannot parse among them), `ruleSummary` counts
//! the same findings per rule, `findingsLow` counts the low-confidence ones, and `findings` lists
//! both. The `summary` string leaves the `syntax` findings out and names the files without analysis.
#![forbid(unsafe_code)]

use std::fs;
use std::process::Command;

const LOW: &str = "namespace Shop;\n\npublic class Low\n{\n    public int[] Items { get; set; }\n}\n";
const BROKEN: &str = "namespace Shop;\n\npublic class Broken\n{\n    public int Size( => ;\n";

#[test]
fn the_json_counts_of_a_csharp_run_with_low_confidence_and_syntax_findings_add_up() {
    let dir = std::env::temp_dir().join(format!("ward-report-counts-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    fs::create_dir_all(&dir).expect("create");
    fs::write(dir.join("Low.cs"), LOW).expect("write");
    fs::write(dir.join("Broken.cs"), BROKEN).expect("write");
    fs::write(dir.join("ward.toml"), "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"**/*.cs\"]\n").expect("write");
    fs::write(dir.join("ward-rules.toml"), "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"csharp.array-property\"]\n").expect("write");
    let out = Command::new(env!("CARGO_BIN_EXE_ward")).args(["check", "--format", "json", "--max-findings", "0"]).current_dir(&dir).env_remove("WARD_JOBS").output().expect("run ward");
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    let stdout = String::from_utf8(out.stdout).expect("utf-8");
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("JSON: {stdout}"));
    let check = &report["checks"][0];
    let listed = check["findings"].as_array().expect("findings");
    let number = |key: &str| check[key].as_u64().unwrap_or_else(|| panic!("{key}: {check}")) as usize;
    let (total, low, hidden) = (number("findingsTotal"), number("findingsLow"), number("findingsHidden"));
    let syntax = listed.iter().filter(|finding| finding["rule"] == "syntax").count();
    assert!(low >= 1 && syntax >= 1, "the project needs both kinds of finding: {check}");
    assert_eq!(listed.len(), total - hidden + low, "findings = findingsTotal - findingsHidden + findingsLow: {check}");
    let by_rule: usize = check["ruleSummary"].as_array().expect("ruleSummary").iter().map(|rule| rule["count"].as_u64().expect("count") as usize).sum();
    assert_eq!(by_rule, total, "ruleSummary adds up to findingsTotal: {check}");
    let summary = check["summary"].as_str().expect("summary");
    assert!(summary.contains(&format!("{} finding(s)", total - syntax)), "the summary counts the findings without the syntax ones: {summary}");
    assert!(summary.contains("file(s) without analysis"), "{summary}");
}

#[test]
fn a_verbose_csharp_run_logs_the_project_index_of_no_other_language() {
    let dir = std::env::temp_dir().join(format!("ward-index-log-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    fs::create_dir_all(&dir).expect("create");
    fs::write(dir.join("Low.cs"), LOW).expect("write");
    fs::write(dir.join("ward.toml"), "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n").expect("write");
    let out = Command::new(env!("CARGO_BIN_EXE_ward")).args(["--verbose", "check"]).current_dir(&dir).env_remove("WARD_JOBS").output().expect("run ward");
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    let log = String::from_utf8(out.stderr).expect("utf-8");
    let indexed: Vec<&str> = log.lines().filter_map(|line| line.split_once("stage=\"project index: ").and_then(|(_, rest)| rest.split('"').next())).collect();
    assert_eq!(indexed, ["CSharp"], "{log}");
}
