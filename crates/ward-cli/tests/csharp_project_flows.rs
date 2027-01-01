//! #1336: the C# taint rules follow a value into a method of another file. Each folder of
//! `tests/fixtures/csharp-project-flows` is a project, and its `expected.txt` lists `file:line` of
//! the findings of `csharp.sql-injection`, in report order.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "support/copy_tree.rs"]
mod copy_tree;
#[path = "support/ward_run.rs"]
mod ward_run;
use copy_tree::copy_tree;
use ward_run::{parse_report, run_check};

const CONFIGURATION: &str = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"**/*.cs\"]\n";
const RULES: &str = "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"csharp.sql-injection\"]\n";

fn check(name: &str) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/csharp-project-flows").join(name);
    let project: PathBuf = std::env::temp_dir().join(format!("ward-csharp-flows-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    copy_tree(&case.join("src"), &project.join("src"));
    fs::write(project.join("ward.toml"), CONFIGURATION).expect("ward.toml");
    fs::write(project.join("ward-rules.toml"), RULES).expect("ward-rules.toml");
    let findings = || {
        let (stdout, stderr) = run_check(&project, &[]);
        let report = parse_report(&stdout, &stderr);
        let found = report["checks"][0]["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}"));
        found.iter().map(|finding| format!("{}:{}", finding["file"].as_str().unwrap_or(""), finding["line"])).collect::<Vec<_>>()
    };
    let cold = findings();
    let warm = findings();
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project));
    let expected: Vec<String> = fs::read_to_string(case.join("expected.txt")).expect("expected.txt").lines().map(str::to_owned).collect();
    assert_eq!(cold, expected, "{name}");
    assert_eq!(warm, cold, "{name}: a warm run reports what a cold one does");
}

#[test]
fn a_value_passed_to_a_method_of_a_used_namespace_is_followed() {
    check("used-namespace");
}

#[test]
fn a_value_passed_to_a_method_of_a_type_visible_without_a_using_is_followed() {
    check("visible-namespaces");
}

#[test]
fn a_call_through_a_field_a_property_or_a_primary_constructor_parameter_is_followed() {
    check("member-receivers");
}

#[test]
fn two_methods_of_one_name_in_one_file_are_told_apart_by_their_class() {
    check("same-named-methods");
}

#[test]
fn a_call_through_an_interface_with_one_implementor_is_followed() {
    check("injected-interface");
}

#[test]
fn an_inherited_member_and_a_base_call_are_followed() {
    check("inherited-members");
}

#[test]
fn a_bare_call_of_a_using_static_type_is_followed() {
    check("static-usings");
}

#[test]
fn a_call_through_a_type_alias_is_followed() {
    check("type-aliases");
}

#[test]
fn a_call_through_a_field_of_another_part_or_of_a_base_class_is_followed() {
    check("other-part-fields");
}

#[test]
fn a_call_on_what_a_factory_returns_is_followed() {
    check("factory-receivers");
}

#[test]
fn a_call_of_an_extension_method_is_followed() {
    check("extension-methods");
}
