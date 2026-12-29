//! #1359: the files of tests and of the targets a manifest declares have compiler facts, and no
//! cached result of them goes stale when a manifest, a test file or a test module changes.

use crate::edited_project::{Edit, Project};
use crate::project::{check, project, step};

const MANIFEST: &str = "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const DECLARED: &str = "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[[test]]\nname = \"x\"\npath = \"extra/x.rs\"\n";
const UNFOUND: &str = "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\nautotests = false\n[[test]]\nname = \"x\"\npath = \"extra/x.rs\"\n";

/// An unused import in a test module.
const LIB: &str = "pub fn run() {}\n\n#[cfg(test)]\nmod tests {\n    use std::rc::Rc;\n}\n";
const TEST: &str = "mod common;\n\n#[test]\nfn t() {\n    common::helper();\n}\n";
/// `idle` is used by nothing.
const COMMON: &str = "pub(crate) fn helper() {}\npub(crate) fn idle() {}\n";
/// Has a finding once a target holds it.
const EXTRA: &str = "use std::cell::Cell;\n";

fn base() -> Project {
    let select = "preset = \"none\"\ninclude = [\"rust.unused-imports\", \"rust.dead-code\"]";
    let files = [("Cargo.toml", MANIFEST), ("src/lib.rs", LIB), ("tests/t.rs", TEST), ("tests/common/mod.rs", COMMON), ("extra/x.rs", EXTRA)];
    project("**/*.rs", select, "", &files)
}

/// The files of the findings of a warm full check after `edit`, which a cold one reports too.
fn after_a_manifest(warm: &Project, manifest: &'static str) -> Vec<String> {
    warm.write("Cargo.toml", manifest);
    let (found, cold) = (check(warm, &[]), check(&warm.cold(), &[]));
    assert_eq!(found.findings, cold.findings, "{manifest}: warm and cold differ");
    files(&found.findings)
}

fn files(findings: &[serde_json::Value]) -> Vec<String> {
    let mut files: Vec<String> = findings.iter().map(|finding| finding["file"].as_str().unwrap_or_default().replace('\\', "/")).collect();
    files.sort();
    files
}

#[test]
fn an_edit_of_the_manifest_alone_changes_which_files_have_facts() {
    let warm = base();
    let found = ["src/lib.rs", "tests/common/mod.rs"];
    assert_eq!(files(&check(&warm, &[]).findings), found);
    assert_eq!(after_a_manifest(&warm, DECLARED), ["extra/x.rs", "src/lib.rs", "tests/common/mod.rs"]);
    assert_eq!(after_a_manifest(&warm, UNFOUND), ["extra/x.rs", "src/lib.rs"]);
    assert_eq!(after_a_manifest(&warm, MANIFEST), found);
}

#[test]
fn a_check_after_an_edit_of_a_test_or_a_test_module_reports_what_a_full_check_does() {
    let warm = base();
    check(&warm, &[]);
    let sequence: [(&str, &str, &str, &[&str]); 8] = [
        ("new test", "tests/u.rs", "use std::rc::Rc;\n", &["src/lib.rs", "tests/common/mod.rs", "tests/u.rs"]),
        ("source", "src/lib.rs", "pub fn run() {\n    let _one = 1;\n}\n\n#[cfg(test)]\nmod tests {\n    use std::rc::Rc;\n}\n", &["src/lib.rs", "tests/common/mod.rs", "tests/u.rs"]),
        ("shared module", "tests/common/mod.rs", "pub(crate) fn helper() {\n    idle();\n}\npub(crate) fn idle() {}\n", &["src/lib.rs", "tests/u.rs"]),
        ("test stops using", "tests/t.rs", "mod common;\n", &["src/lib.rs", "tests/common/mod.rs", "tests/u.rs"]),
        ("test module", "src/lib.rs", "pub fn run() {}\n\n#[cfg(test)]\nmod tests {\n    use std::rc::Rc;\n    fn f(_: Rc<u8>) {}\n    #[test]\n    fn t() {\n        f(Rc::new(1));\n    }\n}\n", &["tests/common/mod.rs", "tests/u.rs"]),
        ("undo the test module", "src/lib.rs", LIB, &["src/lib.rs", "tests/common/mod.rs", "tests/u.rs"]),
        ("undo the shared module", "tests/common/mod.rs", COMMON, &["src/lib.rs", "tests/common/mod.rs", "tests/common/mod.rs", "tests/u.rs"]),
        ("undo the test", "tests/t.rs", TEST, &["src/lib.rs", "tests/common/mod.rs", "tests/u.rs"]),
    ];
    for (what, path, text, expected) in sequence {
        let edit = Edit::Write(path, text);
        let (_, full) = step(&warm, &[edit], &[path], what);
        assert_eq!(files(&full.findings), expected, "{what}");
    }
}

#[test]
fn a_use_that_moves_into_test_code_of_another_file_is_no_longer_one() {
    let lib = "mod user;\npub(crate) fn helper() {}\npub use user::run;\n";
    let used = "pub fn run() {\n    crate::helper();\n}\n#[test]\nfn t() {}\n";
    let warm = project("**/*.rs", "preset = \"none\"\ninclude = [\"rust.dead-code\"]", "", &[("Cargo.toml", MANIFEST), ("src/lib.rs", lib), ("src/user.rs", used)]);
    assert!(check(&warm, &[]).findings.is_empty());
    let sequence: [(&str, &str, &[&str]); 4] = [
        ("moved into a test", "pub fn run() {}\n#[test]\nfn t() {\n    crate::helper();\n}\n", &["src/lib.rs"]),
        ("moved back", used, &[]),
        ("left to tests", "pub fn run() {\n    #[cfg(test)]\n    crate::helper();\n}\n#[test]\nfn t() {}\n", &["src/lib.rs"]),
        ("shipped again", used, &[]),
    ];
    for (what, text, expected) in sequence {
        step(&warm, &[Edit::Write("src/user.rs", text)], &["src/user.rs"], what);
        let (found, cold) = (check(&warm, &[]), check(&warm.cold(), &[]));
        assert_eq!(found.findings, cold.findings, "{what}: warm and cold differ");
        assert_eq!(files(&found.findings), expected, "{what}");
    }
}
