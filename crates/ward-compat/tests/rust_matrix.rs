//! Runs each Rust matrix cell through the real binary: `init`, the clean `check`, an untested
//! module, which must make `coverage` fail, then the seeded violations, which must make every
//! selected gate except `coverage` and `cargo-mutants` fail. The cell's toolchain is selected for
//! Ward only, through `RUSTUP_TOOLCHAIN`, and the edition is written into the fixture's
//! `Cargo.toml`. Runs the rows of the toolchain `WARD_MATRIX_RUST` names (`stable` or `1.85`), with
//! the binary `WARD_BINARY` names; it needs `rustup` with that toolchain, `cargo-llvm-cov` and
//! `cargo-mutants`.
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use ward_compat::csv::{self, Row};
use ward_compat::process::Env;
use ward_compat::project::Project;
use ward_compat::scenario::{self, Cleanup};
use ward_compat::{edits, testdata, tree};

const NOT_VIOLATED: [&str; 2] = ["coverage", "cargo-mutants"];

fn fixture(name: &str) -> PathBuf {
    testdata().join("fixtures/rust-matrix").join(name)
}

fn matrix(name: &str) -> PathBuf {
    testdata().join("rust-matrix").join(name)
}

#[test]
fn every_cell_inits_checks_and_catches_every_violation() {
    let Some(toolchain) = ward_compat::selected("WARD_MATRIX_RUST") else { return };
    let rows = csv::load("rust-matrix/cells.csv").expect("load");
    let cells = csv::with_value(&rows, 0, &toolchain);
    scenario::run_cells(&toolchain, &cells, |row| label(row), |row| run_cell(row));
}

fn label(row: &Row) -> String {
    format!("rust {} edition {} {} {}", row.col(0), row.col(1), row.col(2), row.col(3))
}

fn run_cell(row: &Row) {
    let (toolchain, edition, preset, name) = (row.col(0), row.col(1), row.col(2), row.col(3));
    let env = Env::from([("RUSTUP_TOOLCHAIN".to_owned(), toolchain.to_owned())]);
    let project = Project::new(&ward_compat::ward_binary().expect("ward_binary"), env).expect("new");
    assert_toolchain_is_installed(&project, toolchain);
    project.copy_in(&fixture(name)).expect("copy_in");
    project.write("Cargo.toml", &edits::with_edition(&project.read("Cargo.toml").expect("read"), edition)).expect("write");

    project.init(&["--preset", preset, "--integration", "none", "--yes"]).expect("init");
    let (_, clean) = project.check().expect("check");
    scenario::assert_clean(&clean);

    let untested = matrix("coverage").join(name);
    scenario::assert_untested_fails_coverage(&project, "coverage", &untested, &fixture(name), &["Line coverage", "is below"], Cleanup::Restore).expect("assert_untested_fails_coverage");
    seed_and_check(&project, name, &scenario::gates_to_fail(&clean, &NOT_VIOLATED));
}

fn seed_and_check(project: &Project, name: &str, gates: &[String]) {
    tree::copy(&matrix("violations").join(name), project.dir()).expect("copy");
    let (_, seeded) = project.check().expect("check");
    scenario::assert_caught(&seeded, gates, &["FAILED"]);
}

fn assert_toolchain_is_installed(project: &Project, toolchain: &str) {
    let version = project.run("rustc", &["--version"]).expect("run");
    assert_eq!(version.status, 0, "rustc --version\n{}", version.output());
    if toolchain != "stable" {
        assert!(version.stdout.starts_with(&format!("rustc {toolchain}")), "the toolchain of the cell: {}", version.stdout);
    }
}

#[test]
fn the_rows_name_a_fixture_with_its_violations_and_coverage_trees() {
    for row in csv::load("rust-matrix/cells.csv").expect("load") {
        let name = row.col(3);
        for folder in [fixture(name), matrix("violations").join(name), matrix("coverage").join(name)] {
            assert!(Path::new(&folder).is_dir(), "{}", folder.display());
        }
    }
}
