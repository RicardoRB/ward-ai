//! `ward-parity findings` (#1422), one test per scenario of the issue. The two binaries are shell
//! scripts that report the findings a test gives them, so that each test states the change it means:
//! of one rule's definition, or of a check that several rules share.
// The stand-in binaries are POSIX shell scripts.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `id|category` of the rules both stand-ins bundle.
const RULES: [(&str, &str); 3] =
    [("ward:java/naming", "style"), ("ward:java/unused", "dead-code"), ("ward:java/sql-injection", "security")];

/// `rule file line column certainty` of each finding before any change.
const BEFORE: [&str; 4] = [
    "ward:java/naming A.java 1 1 high",
    "ward:java/unused A.java 2 5 high",
    "ward:java/sql-injection B.java 7 9 high",
    "ward:java/sql-injection B.java 8 9 high",
];

const STAND_IN: &str = r#"#!/bin/sh
here=$(dirname "$0")
if [ "$1" = rules ]; then cat "$0.rules"; exit 0; fi
if [ -f "$0.crash" ]; then echo 'thread panicked' >&2; exit 101; fi
# The project of a fixture case selects its one rule in ward-rules.toml.
if [ -f ward-rules.toml ]; then echo "event=ward-gate rules=1 at_ms=1" >&2; cat "$0.case"; exit 1; fi
ran=$(grep -o 'ward:java/[a-z-]*' ward.toml | wc -l | tr -d ' ')
[ -f "$0.ran" ] && ran=$(cat "$0.ran")
echo "[FINE] event=ward-gate rules=$ran at_ms=1" >&2
cat "$0.report"
exit 1
"#;

struct Fixture {
    root: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).expect("remove the fixture");
    }
}

fn git(directory: &Path, arguments: &[&str]) {
    let output = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@invalid", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(arguments)
        .current_dir(directory)
        .output()
        .expect("git");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

impl Fixture {
    /// A repository of a change with a source tree, and two stand-ins that report `BEFORE`.
    fn new() -> Fixture {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "ward-parity-findings-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let fixture = Fixture { root };
        fixture.write("repo/testdata/A.java", "class A {}\n");
        fixture.write("repo/crates/lib.rs", "\n");
        git(&fixture.root.join("repo"), &["init", "-q"]);
        fixture.commit("the sources");
        for side in ["base", "head"] {
            fixture.write(side, STAND_IN);
            let path = fixture.root.join(side);
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("executable");
            fixture.rules(side, &RULES);
            fixture.reports(side, &BEFORE);
            fixture.case_reports(side, &[]);
        }
        fixture
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.root.join(file);
        fs::create_dir_all(path.parent().expect("a parent")).expect("directories");
        fs::write(path, text).expect("write");
    }

    fn commit(&self, message: &str) {
        git(&self.root.join("repo"), &["add", "-A"]);
        git(&self.root.join("repo"), &["commit", "-qm", message]);
    }

    fn rules(&self, side: &str, rules: &[(&str, &str)]) {
        let rules: Vec<String> = rules
            .iter()
            .map(|(id, category)| format!(r#"{{"id":"{id}","languages":["java"],"category":"{category}"}}"#))
            .collect();
        self.write(&format!("{side}.rules"), &format!(r#"{{"rules":[{}]}}"#, rules.join(",")));
    }

    fn reports(&self, side: &str, findings: &[&str]) {
        self.report(side, findings, "", "[]");
    }

    /// What a stand-in reports for the project of a fixture case.
    fn case_reports(&self, side: &str, findings: &[&str]) {
        let tree = self.root.join(format!("{side}.report"));
        if tree.is_file() {
            fs::rename(&tree, self.root.join(format!("{side}.kept"))).expect("keep");
        }
        self.report(side, findings, "", "[]");
        let report = self.root.join(format!("{side}.report"));
        fs::rename(report, self.root.join(format!("{side}.case"))).expect("the case report");
        if self.root.join(format!("{side}.kept")).is_file() {
            fs::rename(self.root.join(format!("{side}.kept")), self.root.join(format!("{side}.report"))).expect("restore");
        }
    }

    fn report(&self, side: &str, findings: &[&str], errors: &str, skipped: &str) {
        let findings: Vec<String> = findings
            .iter()
            .map(|line| {
                let parts: Vec<&str> = line.split(' ').collect();
                format!(
                    r#"{{"rule":"{}","file":"{}","line":{},"column":{},"certainty":"{}","severity":"error"}}"#,
                    parts[0], parts[1], parts[2], parts[3], parts[4]
                )
            })
            .collect();
        let report = format!(
            r#"{{"checks":[{{"name":"ward","status":"FAILED","stderr":"{errors}","skippedFiles":{skipped},"files":{{"analysed":2}},"findings":[{}]}}]}}"#,
            findings.join(",")
        );
        self.write(&format!("{side}.report"), &report);
    }

    /// Compares the two stand-ins against the last commit: whether it passes, and the output.
    fn compare(&self) -> (Option<i32>, String) {
        let path = |name: &str| self.root.join(name);
        let output = Command::new(env!("CARGO_BIN_EXE_ward-parity"))
            .arg("findings")
            .arg("--reference")
            .arg(path("base"))
            .arg("--candidate")
            .arg(path("head"))
            .args(["--language", "java", "--base", "HEAD"])
            .arg("--source")
            .arg(path("repo"))
            .arg("--repo")
            .arg(path("repo"))
            .output()
            .expect("ward-parity");
        let text = String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr);
        (output.status.code(), text)
    }

    fn fails(&self) -> String {
        let (code, text) = self.compare();
        assert_ne!(code, Some(0), "{text}");
        text
    }

    fn passes(&self) -> String {
        let (code, text) = self.compare();
        assert_eq!(code, Some(0), "{text}");
        text
    }
}

fn intend(fixture: &Fixture, lines: &str) {
    fixture.write("repo/testdata/findings/intended/change.txt", lines);
}

fn accept(fixture: &Fixture, lines: &str) {
    fixture.write("repo/testdata/findings/accepted/change.txt", lines);
}

/// A change of the definition of `ward:java/naming` alone.
fn rule_change(fixture: &Fixture) {
    fixture.reports(
        "head",
        &["ward:java/naming A.java 9 1 high", BEFORE[1], BEFORE[2], BEFORE[3]],
    );
}

/// A change of a check that the injection rule and the unused rule share.
fn shared_check_change(fixture: &Fixture) {
    fixture.reports(
        "head",
        &[BEFORE[0], "ward:java/unused A.java 2 5 low", BEFORE[2]],
    );
}

#[test]
fn a_change_of_one_rule_lists_that_rule_with_what_it_gained_and_lost_and_no_other() {
    let fixture = Fixture::new();
    rule_change(&fixture);
    intend(&fixture, "ward:java/naming | reads the ninth line\n");
    let text = fixture.passes();
    assert!(text.contains("CHANGED RULES: 1\nward:java/naming: +1 -1 [intended: reads the ninth line]"), "{text}");
    assert!(text.contains("  - A.java:1:1 high error\n  + A.java:9:1 high error"), "{text}");
    assert!(!text.contains("ward:java/unused"), "{text}");
    assert!(!text.contains("ward:java/sql-injection"), "{text}");
}

#[test]
fn a_change_of_a_shared_check_lists_every_rule_whose_findings_changed_with_their_certainty() {
    let fixture = Fixture::new();
    shared_check_change(&fixture);
    let text = fixture.fails();
    assert!(text.contains("CHANGED RULES: 2"), "{text}");
    assert!(text.contains("ward:java/unused: +1 -1 [NOT NAMED]\n  - A.java:2:5 high error\n  + A.java:2:5 low error"), "{text}");
    assert!(text.contains("ward:java/sql-injection: +0 -1 [NOT NAMED]\n  - B.java:8:9 high error"), "{text}");
}

#[test]
fn a_rule_the_change_did_not_name_fails_the_check_and_is_named() {
    let fixture = Fixture::new();
    fixture.reports("head", &["ward:java/naming A.java 9 1 high", BEFORE[2], BEFORE[3]]);
    intend(&fixture, "ward:java/naming | reads the ninth line\n");
    let text = fixture.fails();
    assert!(text.contains("FAILED: changed but not named as intended: ward:java/unused\n"), "{text}");
}

#[test]
fn a_name_that_an_earlier_change_left_allows_nothing() {
    let fixture = Fixture::new();
    fixture.write("repo/testdata/findings/intended/earlier.txt", "ward:java/naming | an earlier change\n");
    fixture.commit("an earlier change");
    rule_change(&fixture);
    assert!(fixture.fails().contains("not named as intended: ward:java/naming"));
}

#[test]
fn a_loss_of_a_security_rule_stands_first_and_naming_the_rule_does_not_accept_it() {
    let fixture = Fixture::new();
    shared_check_change(&fixture);
    intend(&fixture, "ward:java/unused | weaker\nward:java/sql-injection | narrower\n");
    let text = fixture.fails();
    let security = text.find("SECURITY RULES THAT REPORT LESS\n  ward:java/sql-injection lost B.java:8:9 high error [NOT ACCEPTED]");
    assert!(security.is_some_and(|at| at < text.find("CHANGED RULES").expect("rules")), "{text}");
    assert!(text.contains("ward:java/sql-injection | B.java:8:9 | <your name> | <why this loss is right>"), "{text}");
    assert!(text.contains("FAILED: 1 losses of security rules that no person accepted"), "{text}");
}

#[test]
fn a_security_loss_passes_only_once_a_person_has_accepted_it() {
    let fixture = Fixture::new();
    shared_check_change(&fixture);
    intend(&fixture, "ward:java/unused | weaker\nward:java/sql-injection | narrower\n");
    // The line as the report prints it, with nobody's name, accepts nothing.
    accept(&fixture, "ward:java/sql-injection | B.java:8:9 | <your name> | <why this loss is right>\n");
    assert!(fixture.fails().contains("in place of the <...>"));
    accept(&fixture, "ward:java/sql-injection | B.java:7:9 | Ana | another finding\n");
    assert!(fixture.fails().contains("[NOT ACCEPTED]"));
    accept(&fixture, "ward:java/sql-injection | B.java:8:9 | Ana | the value is a constant\n");
    let text = fixture.passes();
    assert!(text.contains("[accepted by Ana: the value is a constant]"), "{text}");
}

#[test]
fn a_security_finding_that_turns_low_is_a_loss_and_one_that_turns_high_is_not() {
    let fixture = Fixture::new();
    fixture.reports("head", &[BEFORE[0], BEFORE[1], BEFORE[2], "ward:java/sql-injection B.java 8 9 low"]);
    intend(&fixture, "ward:java/sql-injection | less certain\n");
    assert!(fixture.fails().contains("lost B.java:8:9 high error [NOT ACCEPTED]"));
    fixture.reports("base", &[BEFORE[0], BEFORE[1], BEFORE[2], "ward:java/sql-injection B.java 8 9 low"]);
    fixture.reports("head", &BEFORE);
    assert!(!fixture.passes().contains("SECURITY RULES"));
}

#[test]
fn a_change_that_moves_nothing_says_that_every_finding_is_the_same() {
    let fixture = Fixture::new();
    let text = fixture.passes();
    assert!(text.contains("every finding is the same"), "{text}");
    assert!(!text.contains("CHANGED RULES"), "{text}");
}

#[test]
fn a_rule_that_is_added_or_removed_is_shown_and_has_to_be_named() {
    let fixture = Fixture::new();
    fixture.rules("head", &[RULES[0], RULES[2], ("ward:java/new", "style")]);
    fixture.reports("head", &[BEFORE[0], BEFORE[2], BEFORE[3], "ward:java/new A.java 3 1 high"]);
    let text = fixture.fails();
    assert!(text.contains("ward:java/new [rule added]: +1 -0 [NOT NAMED]"), "{text}");
    assert!(text.contains("ward:java/unused [rule removed]: +0 -1 [NOT NAMED]"), "{text}");
}

#[test]
fn a_security_rule_that_is_gone_is_a_loss_even_without_findings() {
    let fixture = Fixture::new();
    fixture.rules("head", &RULES[..2]);
    fixture.reports("base", &BEFORE[..2]);
    fixture.reports("head", &BEFORE[..2]);
    intend(&fixture, "ward:java/sql-injection | removed\n");
    assert!(fixture.fails().contains("ward:java/sql-injection lost the rule is gone [NOT ACCEPTED]"));
    accept(&fixture, "ward:java/sql-injection | removed | Ana | replaced\n");
    fixture.passes();
}

#[test]
fn a_crash_of_one_side_fails_and_never_reads_as_no_change() {
    for side in ["base", "head"] {
        let fixture = Fixture::new();
        fixture.write(&format!("{side}.crash"), "");
        let text = fixture.fails();
        assert!(text.contains(&format!("the {side} binary cannot be compared")), "{text}");
        assert!(!text.contains("every finding is the same"), "{text}");
    }
}

#[test]
fn an_empty_run_of_one_side_fails() {
    let fixture = Fixture::new();
    fixture.reports("head", &[]);
    intend(&fixture, "ward:java/naming | x\nward:java/unused | x\nward:java/sql-injection | x\n");
    assert!(fixture.fails().contains("the head binary reports no finding at all: an empty run"));
}

#[test]
fn a_file_that_only_one_side_fails_to_analyse_or_leaves_out_fails() {
    let fixture = Fixture::new();
    fixture.report("head", &BEFORE, "A.java ward:java/naming: panicked", "[]");
    let text = fixture.fails();
    assert!(text.contains("only the head binary fails to analyse: A.java ward:java/naming: panicked"), "{text}");
    assert!(!text.contains("every finding is the same"), "{text}");
    fixture.report("head", &BEFORE, "", r#"[{"file":"B.java","reason":"too large"}]"#);
    assert!(fixture.fails().contains("the binaries analysed other files"));
}

#[test]
fn a_binary_that_does_not_run_every_rule_it_bundles_fails() {
    let fixture = Fixture::new();
    fixture.write("head.ran", "2");
    assert!(fixture.fails().contains("rules per check"));
}

/// Neither stand-in finds `naming` on the tree, which has its fixture folder.
fn naming_only_on_its_fixture_case(fixture: &Fixture) {
    fixture.write("repo/testdata/rules/java/naming/violating.java", "class a {}\n");
    fixture.write("repo/testdata/rules/java/naming/expected.txt", "1:1\n");
    for side in ["base", "head"] {
        fixture.reports(side, &BEFORE[1..]);
    }
}

#[test]
fn a_rule_with_no_finding_on_the_tree_is_compared_on_its_fixture_case() {
    let fixture = Fixture::new();
    naming_only_on_its_fixture_case(&fixture);
    fixture.case_reports("base", &["ward:java/naming violating.java 1 1 high"]);
    let text = fixture.fails();
    assert!(text.contains("ward:java/naming: +0 -1 [NOT NAMED]\n  - testdata/rules/java/naming/violating/violating.java:1:1 high error"), "{text}");
    assert!(text.contains("0 rules report nothing on either side"), "{text}");
}

#[test]
fn the_rules_that_still_report_nothing_are_counted_with_why() {
    let fixture = Fixture::new();
    naming_only_on_its_fixture_case(&fixture);
    let text = fixture.passes();
    assert!(text.contains("1 rules report nothing on either side"), "{text}");
    assert!(text.contains("  1: their fixtures expect findings that neither binary reports from the command line: ward:java/naming"), "{text}");
}
