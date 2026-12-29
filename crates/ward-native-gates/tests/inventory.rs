//! Scenario of #1055: the inventory of each fixture equals its committed `expected.txt`.

mod golden;

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;
use golden::{expected, fixtures, render};
use ward_native_gates::domain::dependency::DependencySource;
use ward_native_gates::domain::process::{CommandOutput, CommandRunner};
use ward_native_gates::domain::project::{BuildTool, Project};
use ward_native_gates::infrastructure::dependency::cargo::CargoDependencySource;
use ward_native_gates::infrastructure::dependency::dotnet::DotnetDependencySource;
use ward_native_gates::infrastructure::dependency::gradle::GradleDependencySource;
use ward_native_gates::infrastructure::dependency::maven::MavenDependencySource;
use ward_native_gates::infrastructure::dependency::node::NodeDependencySource;
use ward_native_gates::infrastructure::dependency::python::PythonDependencySource;
use ward_native_gates::infrastructure::dependency::swift::SwiftDependencySource;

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
    let project = Project::new(root, BuildTool::Maven, false);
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
    let project = Project::new(fixtures().join(name), build_tool, false);
    render(&NodeDependencySource.read(&project).expect("inventory"))
}

#[test]
fn npm_lockfile_versions_1_to_3_equal_expected() {
    for name in ["npm-v1", "npm-v2", "npm-v3"] {
        assert_eq!(node(name, BuildTool::Npm), expected(name), "{name}");
    }
}

fn python(name: &str, build_tool: BuildTool) -> String {
    let project = Project::new(fixtures().join(name), build_tool, false);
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
        ("bun-v2", BuildTool::Bun),
        ("bun-workspace", BuildTool::Bun),
    ];
    for (name, tool) in cases {
        assert_eq!(node(name, tool), expected(name), "{name}");
    }
}

#[test]
fn cargo_fixtures_equal_expected() {
    for name in ["cargo", "cargo-workspace"] {
        let project = Project::new(fixtures().join(name), BuildTool::Cargo, false);
        assert_eq!(render(&CargoDependencySource.read(&project).expect("inventory")), expected(name), "{name}");
    }
}

#[test]
fn swift_fixtures_equal_expected() {
    for (name, tool) in [("swiftpm", BuildTool::SwiftPm), ("xcode", BuildTool::Xcode)] {
        let project = Project::new(fixtures().join(name), tool, false);
        assert_eq!(render(&SwiftDependencySource.read(&project).expect("inventory")), expected(name), "{name}");
    }
}

#[test]
fn dotnet_fixtures_equal_expected() {
    for name in ["dotnet-assets", "dotnet-lock"] {
        let project = Project::new(fixtures().join(name), BuildTool::Dotnet, false);
        assert_eq!(render(&DotnetDependencySource.read(&project).expect("inventory")), expected(name), "{name}");
    }
}

/// Answers with the recorded `tsv` folder of the fixture, as the init script would write it.
struct WritesListing(std::path::PathBuf);

impl CommandRunner for WritesListing {
    fn run(&self, arguments: &[String], _: &Path, _: Duration) -> CommandOutput {
        let dir = arguments.iter().find_map(|argument| argument.strip_prefix("-Dward.dependencies.dir=")).expect("output folder");
        for entry in std::fs::read_dir(&self.0).expect("recorded listing") {
            let path = entry.expect("entry").path();
            std::fs::copy(&path, Path::new(dir).join(path.file_name().expect("name"))).expect("copy");
        }
        CommandOutput { exit_code: 0, stdout: String::new(), stderr: String::new(), execution_error: None }
    }
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("folder");
    for entry in std::fs::read_dir(from).expect("read").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() { copy_tree(&entry.path(), &target) } else { std::fs::copy(entry.path(), target).map(drop).expect("copy") }
    }
}

#[test]
fn gradle_fixtures_equal_expected() {
    let locked = Project::new(fixtures().join("gradle-locked"), BuildTool::Gradle, false);
    let source = GradleDependencySource::new(Rc::new(Recorded(String::new())), false);
    assert_eq!(render(&source.read(&locked).expect("inventory")), expected("gradle-locked"));
    let copy = std::env::temp_dir().join(format!("ward-gradle-multi-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&copy));
    copy_tree(&fixtures().join("gradle-multi"), &copy);
    let multi = Project::new(copy.clone(), BuildTool::Gradle, false);
    let source = GradleDependencySource::new(Rc::new(WritesListing(fixtures().join("gradle-multi").join("tsv"))), false);
    let rendered = render(&source.read(&multi).expect("inventory"));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&copy));
    assert_eq!(rendered, expected("gradle-multi"));
}
