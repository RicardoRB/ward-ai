//! Scenario of #1055: the inventory of each fixture equals its committed `expected.txt`.

mod golden;

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;
use golden::{expected, fixtures, render};
use ward_native_gates::domain::dependency::DependencySource;
use ward_native_gates::domain::process::{CommandOutput, CommandRunner};
use ward_native_gates::domain::project::{BuildTool, Project};
use ward_native_gates::infrastructure::dependency::maven::MavenDependencySource;
use ward_native_gates::infrastructure::dependency::node::NodeDependencySource;
use ward_native_gates::infrastructure::dependency::python::PythonDependencySource;

/// Answers every command with the recorded Maven output of the fixture.
struct Recorded(String);

impl CommandRunner for Recorded {
    fn run(&self, _: &[String], _: &Path, _: Duration) -> CommandOutput {
        CommandOutput { exit_code: 0, stdout: self.0.clone(), stderr: String::new(), execution_error: None }
    }
}

fn maven(name: &str) -> String {
    let root = fixtures().join(name);
    let output = std::fs::read_to_string(root.join("mvn-output.txt")).expect("recorded output");
    let project = Project { root, build_tool: BuildTool::Maven, wrapper: false };
    let source = MavenDependencySource::new(Rc::new(Recorded(output)), false);
    render(&source.read(&project).expect("inventory"))
}

#[test]
fn maven_reactor_equals_expected() {
    assert_eq!(maven("maven-reactor"), expected("maven-reactor"));
}

#[test]
fn maven_managed_equals_expected() {
    assert_eq!(maven("maven-managed"), expected("maven-managed"));
}

fn node(name: &str, build_tool: BuildTool) -> String {
    let project = Project { root: fixtures().join(name), build_tool, wrapper: false };
    render(&NodeDependencySource.read(&project).expect("inventory"))
}

#[test]
fn npm_lockfile_versions_1_to_3_equal_expected() {
    for name in ["npm-v1", "npm-v2", "npm-v3"] {
        assert_eq!(node(name, BuildTool::Npm), expected(name), "{name}");
    }
}

fn python(name: &str, build_tool: BuildTool) -> String {
    let project = Project { root: fixtures().join(name), build_tool, wrapper: false };
    render(&PythonDependencySource.read(&project).expect("inventory"))
}

#[test]
fn python_fixtures_equal_expected() {
    for (name, tool) in [("pip", BuildTool::Pip), ("pip-includes", BuildTool::Pip), ("poetry", BuildTool::Poetry), ("uv-single", BuildTool::Uv), ("uv-workspace", BuildTool::Uv)] {
        assert_eq!(python(name, tool), expected(name), "{name}");
    }
}

#[test]
fn node_fixtures_of_every_package_manager_equal_expected() {
    let cases = [
        ("npm-workspace", BuildTool::Npm),
        ("pnpm-v6", BuildTool::Pnpm),
        ("pnpm-v9", BuildTool::Pnpm),
        ("pnpm-workspace", BuildTool::Pnpm),
        ("yarn-classic", BuildTool::Yarn),
        ("yarn-classic-workspace", BuildTool::Yarn),
        ("yarn-berry", BuildTool::Yarn),
        ("yarn-berry-workspace", BuildTool::Yarn),
        ("bun", BuildTool::Bun),
        ("bun-workspace", BuildTool::Bun),
    ];
    for (name, tool) in cases {
        assert_eq!(node(name, tool), expected(name), "{name}");
    }
}
