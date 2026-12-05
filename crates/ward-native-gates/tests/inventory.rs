//! Scenario of #1055: the inventory of each fixture equals its committed `expected.txt`.

mod support;

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;
use support::{expected, fixtures, render};
use ward_native_gates::domain::dependency::DependencySource;
use ward_native_gates::domain::process::{CommandOutput, CommandRunner};
use ward_native_gates::domain::project::{BuildTool, Project};
use ward_native_gates::infrastructure::dependency::maven::MavenDependencySource;
use ward_native_gates::infrastructure::dependency::node::NodeDependencySource;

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
