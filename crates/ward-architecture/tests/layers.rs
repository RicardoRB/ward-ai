use std::path::{Path, PathBuf};
use std::process::Command;
use ward_architecture::{check_crates, check_forbid_unsafe};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

fn workspace_crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn messages(dir: &Path) -> Vec<String> {
    check_crates(dir).map_or_else(|e| vec![e], |v| v.iter().map(ToString::to_string).collect())
}

#[test]
fn clean_fixture_passes() {
    assert_eq!(messages(&fixture("clean")), Vec::<String>::new());
}

#[test]
fn workspace_follows_the_layers() {
    assert_eq!(messages(&workspace_crates()), Vec::<String>::new());
}

#[test]
fn crate_depending_against_the_direction_is_rejected_and_named() {
    assert_eq!(
        messages(&fixture("reverse-crate-edge")),
        ["ward-analysis-api -> ward-cli: crate edge against the layer direction"]
    );
}

#[test]
fn language_crates_may_not_depend_on_each_other() {
    assert_eq!(
        messages(&fixture("sibling-lang-edge")),
        ["ward-lang-jvm -> ward-lang-python: crate edge against the layer direction"]
    );
}

#[test]
fn the_shared_frontend_crate_may_not_use_the_frontend_of_any_family() {
    assert_eq!(
        messages(&fixture("frontend-core-family-edge")),
        ["ward-frontend-core -> ward-frontend: crate edge against the layer direction"]
    );
}

#[test]
fn a_frontend_crate_may_not_use_the_frontend_of_another_family() {
    assert_eq!(
        messages(&fixture("frontend-family-edge")),
        ["ward-frontend-node -> ward-frontend: crate edge against the layer direction"]
    );
}

#[test]
fn domain_module_reaching_infrastructure_is_rejected_and_named() {
    assert_eq!(
        messages(&fixture("domain-imports-infrastructure")),
        ["ward-analysis-api: domain -> infrastructure in src/domain/mod.rs:1"]
    );
}

#[test]
fn application_module_reaching_infrastructure_is_rejected_and_named() {
    assert_eq!(
        messages(&fixture("application-imports-infrastructure")),
        ["ward-analysis-api: application -> infrastructure in src/application/mod.rs:2"]
    );
}

#[test]
fn layer_word_inside_a_string_literal_is_not_an_edge() {
    assert_eq!(
        messages(&fixture("layer-word-in-string")),
        ["ward-analysis-api: domain -> application in src/domain/mod.rs:3"]
    );
}

#[test]
fn every_workspace_crate_forbids_unsafe_code() {
    assert_eq!(
        check_forbid_unsafe(&workspace_crates()).unwrap_or_default(),
        Vec::<String>::new()
    );
}

#[test]
fn crate_without_forbid_unsafe_is_named() {
    assert_eq!(
        check_forbid_unsafe(&fixture("missing-forbid")).unwrap_or_default(),
        ["ward-analysis-api: src/lib.rs lacks #![forbid(unsafe_code)]"]
    );
}

#[test]
fn unsafe_code_fails_the_build() {
    // The fixture is stored as .txt so that no Rust gate reads its deliberate `unsafe`.
    let out = std::env::temp_dir().join("ward-architecture-unsafe");
    std::fs::create_dir_all(&out).expect("temp dir");
    let source = out.join("unsafe_code.rs");
    std::fs::copy(fixture("unsafe_code.rs.txt"), &source).expect("copy fixture");
    let result = Command::new("rustc")
        .args(["--edition", "2024", "--crate-type", "lib", "--out-dir"])
        .arg(&out)
        .arg(&source)
        .output()
        .expect("rustc runs");
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("usage of an `unsafe` block"));
}

#[test]
fn unreadable_manifests_are_errors_not_passes() {
    let invalid = check_crates(&fixture("invalid-manifest")).unwrap_err();
    assert!(invalid.contains("invalid-manifest"), "{invalid}");
    let nameless = check_crates(&fixture("nameless-manifest")).unwrap_err();
    assert_eq!(nameless, "a Cargo.toml has no package name");
    assert!(check_forbid_unsafe(&fixture("nameless-manifest")).is_err());
}
