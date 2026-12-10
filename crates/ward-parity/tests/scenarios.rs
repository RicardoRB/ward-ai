//! The scenarios of #1039 against fake Ward programs (shell scripts that print canned JSON), so
//! they need no jar. `tests/altered-candidate.sh` runs the real jar against an altered wrapper.
// The fake programs are shell scripts, so these scenarios run on Unix only.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ward-parity-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A fake `ward` that prints `json` whatever its arguments.
fn fake(dir: &Path, name: &str, json: &str) -> String {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\ncat <<'EOF'\n{json}\nEOF\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path.to_string_lossy().into_owned()
}

fn parity(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ward-parity"))
        .args(args)
        .output()
        .unwrap()
}

fn text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn finding(file: &str, line: u32, message: &str) -> String {
    format!(
        r#"{{"tool":"ward","rule":"ward:java/x","file":"{file}","line":{line},"column":1,"message":"{message}"}}"#
    )
}

fn document(findings: &[String]) -> String {
    format!(
        r#"{{"checks":[{{"name":"ward","status":"FAILED","durationMs":5,"findings":[{}]}}]}}"#,
        findings.join(",")
    )
}

fn project(dir: &Path, broken: &str) -> PathBuf {
    fs::create_dir_all(dir.join("proj")).unwrap();
    fs::write(dir.join("proj/A.java"), "class A {}").unwrap();
    let list = dir.join("projects.txt");
    fs::write(&list, format!("p | proj | {broken}\n")).unwrap();
    list
}

#[test]
fn json_identical_output_passes() {
    let dir = scratch("json-equal");
    let doc = document(&[finding("A.java", 1, "m")]);
    let (a, b) = (
        fake(&dir, "a", &doc),
        fake(
            &dir,
            "b",
            &doc.replace("\"durationMs\":5", "\"durationMs\":77"),
        ),
    );
    let list = project(&dir, "");
    let out = parity(&[
        "json",
        "--reference",
        &a,
        "--candidate",
        &b,
        "--projects",
        list.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("OK        p"));
}

#[test]
fn json_difference_lists_every_changed_field_and_fails() {
    let dir = scratch("json-diff");
    let a = fake(&dir, "a", &document(&[finding("A.java", 1, "m")]));
    let b = fake(&dir, "b", &document(&[finding("A.java", 2, "m")]));
    let list = project(&dir, "");
    let out = parity(&[
        "json",
        "--reference",
        &a,
        "--candidate",
        &b,
        "--projects",
        list.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out).contains("findings[0].line: reference 1 | candidate 2"),
        "{}",
        text(&out)
    );
}

#[test]
fn json_listed_difference_is_explained() {
    let dir = scratch("json-listed");
    let a = fake(&dir, "a", &document(&[finding("A.java", 1, "m")]));
    let b = fake(&dir, "b", &document(&[finding("A.java", 1, "other")]));
    let list = project(&dir, "");
    let intended = dir.join("intended.txt");
    fs::write(
        &intended,
        "p | checks[0].findings[0].message | the message was reworded\n",
    )
    .unwrap();
    let out = parity(&[
        "json",
        "--reference",
        &a,
        "--candidate",
        &b,
        "--projects",
        list.to_str().unwrap(),
        "--intended",
        intended.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("EXPLAINED p"));
}

#[test]
fn syntax_error_position_and_message_are_ignored() {
    let dir = scratch("syntax-ok");
    let a = fake(
        &dir,
        "a",
        &document(&[finding("A.java", 3, "mismatched input '{'")]),
    );
    let b = fake(
        &dir,
        "b",
        &document(&[finding("A.java", 1, "extraneous ERROR node")]),
    );
    let list = project(&dir, "A.java");
    let out = parity(&[
        "json",
        "--reference",
        &a,
        "--candidate",
        &b,
        "--projects",
        list.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", text(&out));
}

#[test]
fn syntax_error_file_with_a_second_finding_fails() {
    let dir = scratch("syntax-two");
    let a = fake(&dir, "a", &document(&[finding("A.java", 3, "m")]));
    let b = fake(
        &dir,
        "b",
        &document(&[finding("A.java", 1, "m"), finding("A.java", 2, "style")]),
    );
    let list = project(&dir, "A.java");
    let out = parity(&[
        "json",
        "--reference",
        &a,
        "--candidate",
        &b,
        "--projects",
        list.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out).contains("candidate reports 2 findings on the broken file"),
        "{}",
        text(&out)
    );
}

#[test]
fn fixtures_report_the_rule_whose_findings_differ_from_expected() {
    let dir = scratch("fixtures");
    let rule = dir.join("resources/rules/java/x");
    fs::create_dir_all(&rule).unwrap();
    fs::write(rule.join("violating.java"), "class A {}").unwrap();
    fs::write(rule.join("passing.java"), "class B {}").unwrap();
    fs::write(rule.join("expected.txt"), "1:1\n").unwrap();
    // The fake always reports 1:1, so the passing fixture (expected: nothing) must be named.
    let ward = fake(&dir, "w", &document(&[finding("violating.java", 1, "m")]));
    let out = parity(&[
        "fixtures",
        "--candidate",
        &ward,
        "--resources",
        dir.join("resources").to_str().unwrap(),
        "--jobs",
        "1",
    ]);
    let report = text(&out);
    assert_eq!(out.status.code(), Some(1), "{report}");
    assert!(
        report.contains("java/x\n  passing: expected [], found [\"1:1\"]"),
        "{report}"
    );
    assert!(!report.contains("violating:"), "{report}");
}

#[test]
fn corpora_name_each_rule_with_another_count() {
    let dir = scratch("corpora");
    let reports = dir.join("benchmark");
    fs::create_dir_all(&reports).unwrap();
    fs::write(
        reports.join("got-report.txt"),
        "# got v16.2.0, archive sha-256 e562.\nward:javascript/x | findings 2 | labelled 0\n",
    )
    .unwrap();
    // A tar of one project, the way fetch-corpora.sh links it.
    let src = dir.join("src/got-1");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.js"), "x").unwrap();
    let archives = dir.join("out/archives/got");
    fs::create_dir_all(&archives).unwrap();
    let status = Command::new("tar")
        .args([
            "-czf",
            archives.join("got.tar.gz").to_str().unwrap(),
            "-C",
            dir.join("src").to_str().unwrap(),
            "got-1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let one = r#"{"checks":[{"status":"FAILED","findings":[{"rule":"ward:javascript/x","file":"got/a.js","line":1}]}]}"#;
    let ward = fake(&dir, "w", one);
    let out = parity(&[
        "corpora",
        "--candidate",
        &ward,
        "--archives",
        dir.join("out").to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
    ]);
    let report = text(&out);
    assert_eq!(out.status.code(), Some(1), "{report}");
    assert!(
        report.contains("ward:javascript/x | findings 2 | candidate 1"),
        "{report}"
    );
}

#[test]
fn corpora_with_a_reference_compare_with_it_not_with_the_report() {
    let dir = scratch("corpora-ref");
    let reports = dir.join("benchmark");
    fs::create_dir_all(&reports).unwrap();
    fs::write(
        reports.join("got-report.txt"),
        "# got v16.2.0, archive sha-256 e562.\nward:javascript/x | findings 2 | labelled 0\n",
    )
    .unwrap();
    let src = dir.join("src/got-1");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.js"), "x").unwrap();
    let archives = dir.join("out/archives/got");
    fs::create_dir_all(&archives).unwrap();
    let tar = Command::new("tar")
        .args(["-czf", archives.join("got.tar.gz").to_str().unwrap(), "-C"])
        .args([dir.join("src").to_str().unwrap(), "got-1"])
        .status()
        .unwrap();
    assert!(tar.success());
    let one = r#"{"checks":[{"status":"FAILED","findings":[{"rule":"ward:javascript/x","file":"got/a.js","line":1}]}]}"#;
    let ward = fake(&dir, "w", one);
    let jar = fake(&dir, "j", one);
    let out = parity(&[
        "corpora",
        "--candidate",
        &ward,
        "--filter",
        "got",
        "--reference",
        &jar,
        "--archives",
        dir.join("out").to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
}
