//! Every fixture folder of `ward-cli/src/test/resources/build-policy/<tool>/<rule>/`: the
//! `violating` folder reports the lines of `expected.txt` (as `file:line`), the `passing` one
//! reports nothing. `options.txt` has `key=value` lines. These are the folders 0.12.x runs.

mod paths;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use paths::fixtures_root;
use ward_native_gates::application::build_policy::{BuildPolicyGate, BuildPolicySetting};
use ward_native_gates::domain::build_policy::{BuildModelReader, BuildRule};
use ward_native_gates::domain::dependency::{DependencyInventory, DependencySource, InventoryError};
use ward_native_gates::domain::project::{BuildTool, Project};
use ward_native_gates::infrastructure::build_policy::{CargoBuildReader, DotnetBuildReader, FileSystemBuildFiles, GradleBuildReader, MavenBuildReader, NodeBuildReader, PythonBuildReader};

struct NoInventory;

impl DependencySource for NoInventory {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        Err(InventoryError::new(&project.root.to_string_lossy(), "inventory", "not part of this fixture", "none"))
    }
}

fn folders(parent: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(parent).map(|entries| entries.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect()).unwrap_or_default();
    found.sort();
    found
}

fn options(folder: &Path) -> HashMap<String, String> {
    let text = fs::read_to_string(folder.join("options.txt")).unwrap_or_default();
    text.lines().filter_map(|line| line.split_once('=')).map(|(key, value)| (key.to_owned(), value.to_owned())).collect()
}

fn findings(folder: &Path, rule: BuildRule, readers: Vec<Box<dyn BuildModelReader>>, tool: BuildTool) -> Vec<String> {
    let files = FileSystemBuildFiles::new(readers);
    let gate = BuildPolicyGate { name: "policy".to_owned(), files: &files, inventory: &NoInventory };
    let project = Project::new(folder.to_path_buf(), tool, false);
    let setting = BuildPolicySetting { rule, warning: false, options: options(folder) };
    match gate.findings(&project, &[setting]) {
        Ok(found) => found.iter().map(|finding| format!("{}:{}", finding.file.clone().unwrap_or_default(), finding.line.unwrap_or(0))).collect(),
        Err(message) => vec![format!("error: {message}")],
    }
}

fn run_tool(tool: &str, readers: impl Fn() -> Vec<Box<dyn BuildModelReader>>, build_tool: BuildTool) {
    run_tool_except(tool, &[], readers, build_tool);
}

fn run_tool_except(tool: &str, skipped: &[&str], readers: impl Fn() -> Vec<Box<dyn BuildModelReader>>, build_tool: BuildTool) {
    let root = fixtures_root().join("build-policy").join(tool);
    let mut failures = Vec::new();
    let rule_folders = folders(&root);
    assert!(!rule_folders.is_empty(), "no fixtures under {}", root.display());
    for rule_folder in rule_folders {
        let name = rule_folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        if skipped.contains(&name.as_str()) {
            continue;
        }
        let Some(rule) = BuildRule::by_name(&name) else {
            failures.push(format!("{name}: unknown rule"));
            continue;
        };
        let expected: Vec<String> = fs::read_to_string(rule_folder.join("violating/expected.txt")).unwrap_or_default().lines().map(str::to_owned).collect();
        for (kind, wanted) in [("violating", expected), ("passing", Vec::new())] {
            let folder = rule_folder.join(kind);
            let actual = findings(&folder, rule, readers(), build_tool);
            if actual != wanted {
                failures.push(format!("{}: expected {wanted:?} but found {actual:?}", folder.display()));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn maven_fixtures_report_their_expected_lines() {
    run_tool("maven", || vec![Box::new(MavenBuildReader)], BuildTool::Maven);
}

#[test]
fn node_fixtures_report_their_expected_lines() {
    run_tool("node", || vec![Box::new(NodeBuildReader)], BuildTool::Npm);
}

#[test]
fn python_fixtures_report_their_expected_lines() {
    run_tool("python", || vec![Box::new(PythonBuildReader)], BuildTool::Maven);
}

#[test]
fn cargo_fixtures_report_their_expected_lines() {
    run_tool("cargo", || vec![Box::new(CargoBuildReader)], BuildTool::Maven);
}

#[test]
fn dotnet_fixtures_report_their_expected_lines() {
    run_tool("dotnet", || vec![Box::new(DotnetBuildReader)], BuildTool::Maven);
}

#[test]
fn gradle_fixtures_report_their_expected_lines_except_those_that_need_the_lockfile_inventory() {
    // dependency-convergence reads the Gradle lockfile through the dependency inventory, which
    // is not ported yet; the other rules of the folder read the scripts and the catalog.
    run_tool_except("gradle", &["dependency-convergence"], || vec![Box::new(GradleBuildReader)], BuildTool::Gradle);
}
