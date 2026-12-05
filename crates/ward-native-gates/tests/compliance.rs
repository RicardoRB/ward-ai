//! Scenario of #1055: on this repository, `ward sbom` and `ward licenses` give the committed
//! `compliance/` files, except the tool name and version. It resolves the Maven tree with the
//! local repository (`--offline`), so it runs where `~/.m2` holds the dependencies of 0.12.x.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use ward_native_gates::domain::project::{BuildTool, Project};
use ward_native_gates::infrastructure::bootstrap::{notice_service, sbom_service};
use ward_native_gates::infrastructure::process::ProcessRunner;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("repository root")
}

fn project() -> Project {
    Project { root: repository(), build_tool: BuildTool::Maven, wrapper: true }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").expect("HOME"))
}

fn runtime() -> Vec<String> {
    vec!["runtime".to_owned()]
}

#[test]
#[ignore = "runs Maven over the repository: cargo test -p ward-native-gates --test compliance -- --ignored"]
fn sbom_equals_the_committed_file_except_the_tool_version() {
    let service = sbom_service(Rc::new(ProcessRunner), &home(), None, true, "0.12.4");
    let document = service.generate(&project(), &runtime(), None).expect("sbom");
    let committed = std::fs::read_to_string(repository().join("compliance/sbom.json")).expect("committed sbom");
    assert_eq!(document.content, committed);
}

#[test]
#[ignore = "runs Maven over the repository: cargo test -p ward-native-gates --test compliance -- --ignored"]
fn licenses_equal_the_committed_file() {
    let service = notice_service(Rc::new(ProcessRunner), &home(), None, true);
    let document = service.generate(&project(), &runtime()).expect("licenses");
    let committed = std::fs::read_to_string(repository().join("compliance/THIRD-PARTY-LICENSES")).expect("committed notice");
    assert_eq!(document.content, committed);
}
