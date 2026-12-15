//! Runs each Swift matrix cell through the real binary: `init`, the clean `check`, an untested
//! file, which must make `swift-coverage` fail, then the seeded violations, which must make every
//! selected gate except `swift-coverage` fail, and the layer rule report them. With the standard
//! preset `swift-build` passes on the violations, because only strict treats warnings as errors.
//! Runs the rows of the Xcode `WARD_MATRIX_SWIFT` names, for the fixture `WARD_MATRIX_FIXTURE`
//! names when set. `DEVELOPER_DIR` selects the Xcode for Ward only: `/Applications/Xcode_<version>.app/
//! Contents/Developer`, unless `WARD_MATRIX_DEVELOPER_DIR` overrides the path.
#![forbid(unsafe_code)]

use std::path::PathBuf;
use ward_compat::csv::{self, Row};
use ward_compat::process::Env;
use ward_compat::project::Project;
use ward_compat::scenario::{self, Cleanup};
use ward_compat::{testdata, tree};

const NOT_VIOLATED: [&str; 1] = ["swift-coverage"];
const STANDARD_PASSES: [&str; 1] = ["swift-build"];
/// The style whose layers match the fixtures' Domain and Infrastructure folders, so the layer rule
/// applies to the seeded violation.
const ARCHITECTURE: &str = "clean";

fn fixture(name: &str) -> PathBuf {
    testdata().join("fixtures/swift-matrix").join(name)
}

fn matrix(name: &str) -> PathBuf {
    testdata().join("swift-matrix").join(name)
}

#[test]
fn every_cell_inits_checks_and_catches_every_violation() {
    let Some(xcode) = ward_compat::selected("WARD_MATRIX_SWIFT") else { return };
    let rows = csv::load("swift-matrix/cells.csv").expect("load");
    let cells = csv::with_fixture(csv::with_value(&rows, 0, &xcode), 3, csv::fixture_filter().as_deref());
    scenario::run_cells(&xcode, &cells, |row| label(row), |row| run_cell(row));
}

fn label(row: &Row) -> String {
    format!("xcode {} {} {} {}", row.col(0), row.col(1), row.col(2), row.col(3))
}

fn developer_dir(xcode: &str) -> String {
    std::env::var("WARD_MATRIX_DEVELOPER_DIR").unwrap_or_else(|_| format!("/Applications/Xcode_{xcode}.app/Contents/Developer"))
}

fn run_cell(row: &Row) {
    let (xcode, preset, name) = (row.col(0), row.col(2), row.col(3));
    let env = Env::from([("DEVELOPER_DIR".to_owned(), developer_dir(xcode))]);
    let project = Project::new(&ward_compat::ward_binary().expect("ward_binary"), env).expect("new");
    let version = project.run("xcodebuild", &["-version"]).expect("run");
    let reported = version.stdout.lines().next().unwrap_or("").trim().to_owned();
    assert_eq!(reported, format!("Xcode {xcode}"), "Xcode selected for cell {xcode}, from:\n{}", version.output());
    project.copy_in(&fixture(name)).expect("copy_in");

    project.init(&["--preset", preset, "--architecture", ARCHITECTURE, "--integration", "none", "--yes"]).expect("init");
    let (_, clean) = project.check().expect("check");
    scenario::assert_clean(&clean);

    let untested = matrix("coverage").join(name);
    scenario::assert_untested_fails_coverage(&project, "swift-coverage", &untested, &fixture(name), &["Line coverage"], Cleanup::Restore).expect("assert_untested_fails_coverage");
    tree::copy(&matrix("violations").join(name), project.dir()).expect("copy");
    let (run, seeded) = project.check().expect("check");
    assert!(run.stdout.contains("ward:architecture/layers"), "seeded layer violation reported by ward:architecture/layers\n{}", run.stdout);
    scenario::assert_caught(&seeded, &gates_to_fail(&clean, preset), &["FAILED"]);
}

/// The gates the violations fail: all but `swift-coverage`, and with the standard preset not
/// `swift-build`.
fn gates_to_fail(clean: &ward_compat::report::Report, preset: &str) -> Vec<String> {
    let exempt: Vec<&str> = if preset == "standard" { [NOT_VIOLATED.as_slice(), STANDARD_PASSES.as_slice()].concat() } else { NOT_VIOLATED.to_vec() };
    scenario::gates_to_fail(clean, &exempt)
}

#[test]
fn every_row_names_a_fixture_with_its_violations_and_coverage_trees() {
    for row in csv::load("swift-matrix/cells.csv").expect("load") {
        for folder in [fixture(row.col(3)), matrix("violations").join(row.col(3)), matrix("coverage").join(row.col(3))] {
            assert!(folder.is_dir(), "{} of {}", folder.display(), label(&row));
        }
    }
}

#[test]
fn every_xcode_of_the_cells_has_a_runner() {
    let xcodes = csv::load("swift-matrix/xcodes.csv").expect("load");
    for row in csv::load("swift-matrix/cells.csv").expect("load") {
        assert_eq!(csv::with_value(&xcodes, 0, row.col(0)).len(), 1, "xcodes.csv row for Xcode {}", row.col(0));
    }
}
