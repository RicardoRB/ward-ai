//! Runs each Node matrix cell through the real binary: `init`, the clean `check`, an untested
//! source file, which must make `coverage` fail, then the seeded violations, which must make every
//! selected gate except `stryker` and `coverage` fail. Runs the rows of the Node version
//! `WARD_MATRIX_NODE` names (a major, or a major and minor), for the fixture `WARD_MATRIX_FIXTURE`
//! names when set; the `node` on the `PATH` must be that version.
#![forbid(unsafe_code)]

use std::path::PathBuf;
use ward_compat::csv::{self, Row};
use ward_compat::process::Env;
use ward_compat::project::Project;
use ward_compat::scenario::{self, Cleanup};
use ward_compat::{edits, testdata, tree};

const NOT_VIOLATED: [&str; 2] = ["stryker", "coverage"];

fn fixture(name: &str) -> PathBuf {
    testdata().join("fixtures/node-matrix").join(name)
}

fn matrix(name: &str) -> PathBuf {
    testdata().join("node-matrix").join(name)
}

#[test]
fn every_cell_inits_checks_and_catches_every_violation() {
    let Some(node) = ward_compat::selected("WARD_MATRIX_NODE") else { return };
    let rows = csv::load("node-matrix/cells.csv").expect("load");
    let cells = csv::with_fixture(csv::with_value(&rows, 0, &node), 1, csv::fixture_filter().as_deref());
    scenario::run_cells(&node, &cells, |row| label(row), |row| run_cell(row));
}

fn label(row: &Row) -> String {
    format!("node {} {} {} {}", row.col(0), row.col(1), row.col(2), row.col(3))
}

/// Whether the runtime `reported` by `node --version` is the cell's `node`, a major or a major
/// and minor.
fn is_runtime(node: &str, reported: &str) -> bool {
    let version = reported.trim().trim_start_matches('v');
    version == node || version.starts_with(&format!("{node}."))
}

fn run_cell(row: &Row) {
    let (node, name, preset) = (row.col(0), row.col(1), row.col(2));
    let project = Project::new(&ward_compat::ward_binary().expect("ward_binary"), Env::new()).expect("new");
    let runtime = project.run("node", &["--version"]).expect("run").stdout;
    assert!(is_runtime(node, &runtime), "Wrong runtime: the cell needs Node {node}, node --version reports {runtime}");

    project.copy_in(&fixture(name)).expect("copy_in");
    let packages = edits::parse_packages(row.col(3));
    if !packages.is_empty() {
        let edited = edits::with_packages(&project.read("package.json").expect("read"), &packages).unwrap_or_else(|e| panic!("{e}"));
        project.write("package.json", &edited).expect("write");
    }
    project.write(".nvmrc", &format!("{node}\n")).expect("write");
    project.git_init().expect("git_init");
    project.init(&["--preset", preset, "--yes"]).expect("init");

    let (clean_run, clean) = project.check().expect("check");
    assert_eq!(clean_run.status, 0, "clean check exit code; output: {}", clean_run.stdout);
    scenario::assert_clean(&clean);

    if !name.starts_with("angular") {
        let untested = matrix("coverage").join(name);
        scenario::assert_untested_fails_coverage(&project, "coverage", &untested, &fixture(name), &["Line coverage"], Cleanup::Remove).expect("assert_untested_fails_coverage");
    }
    tree::copy(&matrix("violations").join(name), project.dir()).expect("copy");
    let (_, seeded) = project.check().expect("check");
    // A seeded syntax error makes a gate error out rather than fail, so either status catches it.
    scenario::assert_caught(&seeded, &scenario::gates_to_fail(&clean, &NOT_VIOLATED), &["FAILED", "EXECUTION_ERROR"]);
}

#[test]
fn the_runtime_matches_a_major_or_a_major_and_minor() {
    assert!(is_runtime("22", "v22.12.0\n"));
    assert!(is_runtime("22.12", "v22.12.0\n"));
    assert!(!is_runtime("22", "v220.1.0"));
    assert!(!is_runtime("22.12", "v22.1.0"));
}

#[test]
fn every_row_names_a_fixture_with_its_violations_and_a_coverage_tree_unless_it_is_angular() {
    for row in csv::load("node-matrix/cells.csv").expect("load") {
        let name = row.col(1);
        assert!(fixture(name).is_dir() && matrix("violations").join(name).is_dir(), "{}", label(&row));
        assert!(name.starts_with("angular") || matrix("coverage").join(name).is_dir(), "coverage tree of {}", label(&row));
    }
}

#[test]
fn every_fixture_with_a_package_row_has_a_package_json_the_edit_can_read() {
    for row in csv::load("node-matrix/cells.csv").expect("load").iter().filter(|row| !row.col(3).is_empty()) {
        let package = std::fs::read_to_string(fixture(row.col(1)).join("package.json")).expect("a package.json");
        edits::with_packages(&package, &edits::parse_packages(row.col(3))).unwrap_or_else(|e| panic!("{}: {e}", label(row)));
    }
}
