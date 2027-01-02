//! Scenario of #1055: the inventory of each fixture equals its committed `expected.txt`.

mod golden;

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;
use golden::{ProjectCopy, expected, render};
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
use ward_native_gates::infrastructure::dependency::ToolchainDependencies;

/// Answers every command with the recorded Maven output of the fixture.
struct Recorded(String);

impl CommandRunner for Recorded {
    fn run(&self, _: &[String], _: &Path, _: Duration) -> CommandOutput {
        CommandOutput { exit_code: 0, stdout: self.0.clone(), stderr: String::new(), execution_error: None }
    }
}

/// The inventory of a Maven build at `root` whose `mvn` prints `output`.
fn maven_at(root: &Path, output: String) -> String {
    let project = Project::new(root.to_path_buf(), BuildTool::Maven, false);
    let source = MavenDependencySource::new(Rc::new(Recorded(output)), false);
    render(&source.read(&project).expect("inventory"))
}

fn recorded_output(root: &Path) -> String {
    std::fs::read_to_string(root.join("mvn-output.txt")).expect("recorded output")
}

fn maven(name: &str) -> String {
    let copy = ProjectCopy::of_fixture(name);
    maven_at(copy.root(), recorded_output(copy.root()))
}

#[test]
fn maven_reactor_equals_expected() {
    assert_eq!(maven("maven-reactor"), expected("maven-reactor"));
}

#[test]
fn maven_managed_equals_expected() {
    assert_eq!(maven("maven-managed"), expected("maven-managed"));
}

/// The inventory of a copy of the fixture `name`, read by the source of its build tool.
fn read(source: &dyn DependencySource, name: &str, build_tool: BuildTool) -> String {
    let copy = ProjectCopy::of_fixture(name);
    let project = Project::new(copy.root().to_path_buf(), build_tool, false);
    render(&source.read(&project).expect("inventory"))
}

#[test]
fn npm_lockfile_versions_1_to_3_equal_expected() {
    for name in ["npm-v1", "npm-v2", "npm-v3"] {
        assert_eq!(read(&NodeDependencySource, name, BuildTool::Npm), expected(name), "{name}");
    }
}

#[test]
fn python_fixtures_equal_expected() {
    for (name, tool) in [("pip", BuildTool::Pip), ("pip-includes", BuildTool::Pip), ("poetry", BuildTool::Poetry), ("uv-single", BuildTool::Uv), ("uv-workspace", BuildTool::Uv)] {
        assert_eq!(read(&PythonDependencySource, name, tool), expected(name), "{name}");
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
        assert_eq!(read(&NodeDependencySource, name, tool), expected(name), "{name}");
    }
}

#[test]
fn cargo_fixtures_equal_expected() {
    for name in ["cargo", "cargo-workspace"] {
        assert_eq!(read(&CargoDependencySource, name, BuildTool::Cargo), expected(name), "{name}");
    }
}

#[test]
fn swift_fixtures_equal_expected() {
    for (name, tool) in [("swiftpm", BuildTool::SwiftPm), ("xcode", BuildTool::Xcode)] {
        assert_eq!(read(&SwiftDependencySource, name, tool), expected(name), "{name}");
    }
}

#[test]
fn dotnet_fixtures_equal_expected() {
    for name in ["dotnet-assets", "dotnet-lock"] {
        assert_eq!(read(&DotnetDependencySource, name, BuildTool::Dotnet), expected(name), "{name}");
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

#[test]
fn gradle_fixtures_equal_expected() {
    let locked = GradleDependencySource::new(Rc::new(Recorded(String::new())), false);
    assert_eq!(read(&locked, "gradle-locked", BuildTool::Gradle), expected("gradle-locked"));
    let copy = ProjectCopy::of_fixture("gradle-multi");
    let multi = Project::new(copy.root().to_path_buf(), BuildTool::Gradle, false);
    let source = GradleDependencySource::new(Rc::new(WritesListing(copy.root().join("tsv"))), false);
    assert_eq!(render(&source.read(&multi).expect("inventory")), expected("gradle-multi"));
}

/// What `mvn` prints for a POM that declares nothing, which is what the gates get from the real one
/// for `maven-managed`.
const NOTHING_DECLARED: &str = "[INFO] --- dependency:3.11.0:tree (default-cli) @ managed ---\n[INFO] 1 dev.example:managed:jar:1.0.0\n[INFO] #\n";

/// The read that the `vulnerabilities` and `dependency-trust` gates make of a project, with a fake
/// `mvn` in place of the process.
fn gate_read(root: &Path, output: &str) -> String {
    let dependencies = ToolchainDependencies::new(Rc::new(Recorded(output.to_owned())), false);
    let project = Project::new(root.to_path_buf(), BuildTool::Maven, false);
    render(&dependencies.read(&project).expect("inventory"))
}

#[test]
fn a_gate_after_the_inventory_tests_reads_what_it_reads_in_a_clean_checkout() {
    let checkout = ProjectCopy::of_fixture("maven-managed");
    let test_copy = ProjectCopy::of(checkout.root());
    assert_eq!(maven_at(test_copy.root(), recorded_output(test_copy.root())), expected("maven-managed"));
    assert!(!checkout.root().join(".ward").exists());
    assert_eq!(gate_read(checkout.root(), NOTHING_DECLARED), "[] (none)\n");
}

#[test]
fn the_inventory_tests_do_not_read_the_graph_that_a_gate_left() {
    let checkout = ProjectCopy::of_fixture("maven-managed");
    assert_eq!(gate_read(checkout.root(), NOTHING_DECLARED), "[] (none)\n");
    let output = recorded_output(checkout.root());
    assert_eq!(maven_at(checkout.root(), output.clone()), "[] (none)\n", "the gate left no graph to reuse");
    let test_copy = ProjectCopy::of(checkout.root());
    assert_eq!(maven_at(test_copy.root(), output), expected("maven-managed"));
}

#[test]
fn a_project_copy_holds_no_cache_and_is_removed_also_when_the_test_fails() {
    let checkout = ProjectCopy::of_fixture("maven-managed");
    gate_read(checkout.root(), NOTHING_DECLARED);
    let removed = std::panic::catch_unwind(|| {
        let copy = ProjectCopy::of(checkout.root());
        assert!(copy.root().join("pom.xml").is_file() && !copy.root().join(".ward").exists());
        std::panic::panic_any(copy.root().to_path_buf());
    });
    let root = removed.expect_err("the failing test").downcast::<std::path::PathBuf>().expect("the copy was complete");
    assert!(!root.exists());
}

/// A test that names the fixture folder can write a cache into it, so only `golden` names it.
#[test]
fn only_the_copying_module_names_the_inventory_fixtures() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut naming = Vec::new();
    rust_files_naming(&crates, &[concat!("dependency", "-inventory\""), concat!("dependency", "-inventory/")], &mut naming);
    let others: Vec<_> = naming.iter().filter(|file| !file.ends_with("ward-native-gates/tests/golden/mod.rs")).collect();
    assert!(others.is_empty(), "read a ProjectCopy instead of the committed fixture: {others:?}");
    assert_eq!(naming.len(), 1, "the scan no longer finds the module that does name it");
}

fn rust_files_naming(folder: &Path, texts: &[&str], found: &mut Vec<std::path::PathBuf>) {
    for path in std::fs::read_dir(folder).expect("read").map(|entry| entry.expect("entry").path()) {
        if path.is_dir() {
            rust_files_naming(&path, texts, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") && names_any(&path, texts) {
            found.push(path);
        }
    }
}

fn names_any(source: &Path, texts: &[&str]) -> bool {
    let source = std::fs::read_to_string(source).expect("source");
    texts.iter().any(|text| source.contains(text))
}
