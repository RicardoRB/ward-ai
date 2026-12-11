//! #639: the Java taint rules follow a value across files that share no call chain from a source to
//! a sink: a flow that reaches a method in another file is also reported at that method's sink; a
//! value stored in a static field of one class and read into a sink in another, and one that a
//! getter returns from a field another method stored it in, are followed; `this.other.f` is not
//! `f`. Each folder of `tests/fixtures/java-project-flows` is a project, and its `expected.txt`
//! lists `file:line confidence` of the findings of `java.command-injection`, in order.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const CONFIGURATION: &str = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"**/*.java\"]\n";
const RULES: &str = "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"java.command-injection\"]\n\n[rules.java.command-injection]\nmin-confidence = \"possible\"\n";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/java-project-flows")
}

/// A copy of the project of `case` in a fresh directory, with the configuration of the rule.
fn copied(case: &Path) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("ward-java-flows-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    copy_tree(&case.join("src"), &dir.join("src"));
    fs::write(dir.join("ward.toml"), CONFIGURATION).expect("ward.toml");
    fs::write(dir.join("ward-rules.toml"), RULES).expect("ward-rules.toml");
    dir
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create");
    for entry in fs::read_dir(from).expect("read") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("copy");
        }
    }
}

/// The findings of `ward check` in `project` as `file:line confidence`, in report order.
fn findings(project: &Path) -> Vec<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_ward"))
        .args(["check", "--format", "json", "--max-findings", "0"])
        .current_dir(project)
        .env_remove("WARD_JOBS")
        .output()
        .expect("run ward");
    let stdout = String::from_utf8(out.stdout).expect("utf-8");
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("JSON: {stdout}\n{}", String::from_utf8_lossy(&out.stderr)));
    let found = report["checks"][0]["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}"));
    found
        .iter()
        .map(|finding| format!("{}:{} {}", finding["file"].as_str().unwrap_or(""), finding["line"], finding["flowConfidence"].as_str().unwrap_or("")))
        .collect()
}

fn expected(case: &Path) -> Vec<String> {
    fs::read_to_string(case.join("expected.txt")).expect("expected.txt").lines().map(str::to_owned).collect()
}

fn check(name: &str) {
    let case = fixtures().join(name);
    let project = copied(&case);
    let cold = findings(&project);
    let warm = findings(&project);
    let _ = fs::remove_dir_all(&project);
    assert_eq!(cold, expected(&case), "{name}");
    assert_eq!(warm, cold, "{name}: a warm run reports what a cold one does");
}

#[test]
fn a_flow_into_a_method_of_another_file_is_reported_at_its_sink_as_well_as_at_the_call() {
    check("sink-in-another-file");
}

#[test]
fn a_flow_through_a_method_that_only_passes_the_value_on_is_reported_at_the_call_and_at_the_sink() {
    check("sink-through-a-middle-file");
}

#[test]
fn a_sink_method_that_callers_pass_only_constants_is_not_reported() {
    check("sink-after-constants-only");
}

#[test]
fn a_value_that_the_caller_checks_against_an_allow_list_is_not_reported_at_the_sink() {
    check("sanitised-caller");
}

#[test]
fn a_sink_that_two_parameters_reach_is_reported_once() {
    check("sink-reached-by-two-parameters");
}

#[test]
fn a_static_field_that_one_class_stores_a_tainted_value_in_is_a_source_in_another() {
    check("static-field");
}

#[test]
fn a_getter_that_returns_a_field_another_method_stored_a_tainted_value_in_is_a_source() {
    check("getter-of-a-tainted-field");
}

#[test]
fn every_folder_of_the_fixtures_is_run() {
    let mut folders: Vec<String> = fs::read_dir(fixtures())
        .expect("fixtures")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    assert_eq!(
        folders,
        ["getter-of-a-tainted-field", "sanitised-caller", "sink-after-constants-only", "sink-in-another-file", "sink-reached-by-two-parameters", "sink-through-a-middle-file", "static-field"]
    );
}
