//! Runs each Python matrix cell through the real binary: `init`, the clean `check`, an untested
//! module, which must make `coverage` fail, then the seeded violations, which must make every
//! selected gate except `coverage` and `mutmut` fail. Each cell runs under its interpreter, which
//! is first on the `PATH` of the Ward process only. Runs the rows of the Python version
//! `WARD_MATRIX_PYTHON` names, for the fixture `WARD_MATRIX_FIXTURE` names when set; it needs `uv`
//! (and `poetry` for the Poetry rows).
#![cfg(unix)]
#![forbid(unsafe_code)]

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use ward_compat::csv::{self, Row};
use ward_compat::process::{self, Env};
use ward_compat::project::Project;
use ward_compat::scenario::{self, Cleanup};
use ward_compat::{edits, testdata, tree};

const NOT_VIOLATED: [&str; 2] = ["coverage", "mutmut"];
const LAYERS: &str = "ward:architecture/layers";

fn fixture(name: &str) -> PathBuf {
    testdata().join("fixtures/python-matrix").join(name)
}

fn matrix(name: &str) -> PathBuf {
    testdata().join("python-matrix").join(name)
}

/// The file the engine's layer rule flags in each fixture's seeded violations.
fn layer_violation(fixture: &str) -> Option<&'static str> {
    match fixture {
        // init writes the controller-repository layers only for JVM sources and the FastAPI layout (#1246).
        "fastapi-uv" => Some("app/routers/cross.py"),
        _ => None,
    }
}

#[test]
fn every_cell_inits_checks_and_catches_every_violation() {
    let Some(python) = ward_compat::selected("WARD_MATRIX_PYTHON") else { return };
    let rows = csv::load("python-matrix/cells.csv").expect("load");
    let cells = csv::with_fixture(csv::with_value(&rows, 0, &python), 3, csv::fixture_filter().as_deref());
    scenario::run_cells(&python, &cells, |row| label(row), |row| run_cell(row));
}

fn label(row: &Row) -> String {
    format!("python {} {} {} {} {}", row.col(0), row.col(1), row.col(2), row.col(3), row.col(4))
}

fn run_cell(row: &Row) {
    let (python, manager, preset, name) = (row.col(0), row.col(1), row.col(2), row.col(3));
    let interpreter = find(python);
    let bin = Project::new(&ward_compat::ward_binary().expect("ward_binary"), Env::new()).expect("new");
    let env = environment(python, &interpreter, bin.dir());
    let project = Project::new(&ward_compat::ward_binary().expect("ward_binary"), env).expect("new");
    project.copy_in(&fixture(name)).expect("copy_in");
    project.write(".python-version", &format!("{python}\n")).expect("write");
    pin_packages(&project, row.col(4));
    prepare_manager(&project, manager, &interpreter);

    project.init(&["--preset", preset, "--integration", "none", "--yes"]).expect("init");
    let (_, clean) = project.check().expect("check");
    scenario::assert_clean(&clean);
    assert!(!clean.raw.contains(LAYERS), "engine layer findings, clean\n{}", clean.raw);

    let untested = matrix("coverage").join(name);
    scenario::assert_untested_fails_coverage(&project, "coverage", &untested, &fixture(name), &["Line coverage", "is below"], Cleanup::Remove).expect("assert_untested_fails_coverage");
    tree::copy(&matrix("violations").join(name), project.dir()).expect("copy");
    let (_, seeded) = project.check().expect("check");
    assert_layer_violation(&seeded.raw, name);
    scenario::assert_caught(&seeded, &scenario::gates_to_fail(&clean, &NOT_VIOLATED), &["FAILED"]);
}

/// The layer rule flags the seeded controller or router, where the fixture has one.
fn assert_layer_violation(report: &str, name: &str) {
    if let Some(file) = layer_violation(name) {
        assert!(report.contains(LAYERS) && report.contains(file), "{LAYERS} on {file}\n{report}");
    }
}

/// Applies the row's packages column to the fixture's `pyproject.toml`.
fn pin_packages(project: &Project, packages: &str) {
    if packages.trim().is_empty() {
        return;
    }
    let pinned = edits::pin_python_packages(&project.read("pyproject.toml").expect("read"), packages).unwrap_or_else(|e| panic!("{e}"));
    project.write("pyproject.toml", &pinned).expect("write");
}

/// Puts `python` first for the Ward process, and makes uv use it without downloading one.
fn environment(python: &str, interpreter: &str, bin: &Path) -> Env {
    for name in ["python3", "python"] {
        symlink(interpreter, bin.join(name)).expect("link the interpreter");
    }
    Env::from([
        ("PATH".to_owned(), process::path_with_first(bin).expect("path_with_first")),
        ("UV_PYTHON".to_owned(), python.to_owned()),
        ("UV_PYTHON_DOWNLOADS".to_owned(), "never".to_owned()),
    ])
}

/// The interpreter uv finds for `python`.
fn find(python: &str) -> String {
    let found = process::exec(Path::new("uv"), &["python", "find", python], Path::new("."), &Env::new()).expect("exec");
    assert_eq!(found.status, 0, "uv python find {python}\n{}", found.output());
    found.stdout.trim().to_owned()
}

/// Creates the manager's environment the way a user would before init: pip gets a venv, Poetry an env.
fn prepare_manager(project: &Project, manager: &str, interpreter: &str) {
    match manager {
        "pip" => {
            assert_eq!(project.run(interpreter, &["-m", "venv", ".venv"]).expect("run").status, 0, "python -m venv");
            let venv = project.path(".venv/bin/python");
            let upgrade = project.run(&venv.to_string_lossy(), &["-m", "pip", "install", "--upgrade", "pip"]).expect("run");
            assert_eq!(upgrade.status, 0, "pip install --upgrade pip\n{}", upgrade.output());
        }
        "poetry" => {
            let used = project.run("poetry", &["env", "use", interpreter]).expect("run");
            assert_eq!(used.status, 0, "poetry env use\n{}", used.output());
        }
        _ => {}
    }
}

#[test]
fn every_row_names_a_fixture_with_its_violations_and_coverage_trees() {
    for row in csv::load("python-matrix/cells.csv").expect("load") {
        for folder in [fixture(row.col(3)), matrix("violations").join(row.col(3)), matrix("coverage").join(row.col(3))] {
            assert!(folder.is_dir(), "{} of {}", folder.display(), label(&row));
        }
    }
}

#[test]
fn a_package_pin_names_a_requirement_the_fixture_declares() {
    for row in csv::load("python-matrix/cells.csv").expect("load").iter().filter(|row| !row.col(4).is_empty()) {
        let pyproject = std::fs::read_to_string(fixture(row.col(3)).join("pyproject.toml")).expect("a pyproject");
        edits::pin_python_packages(&pyproject, row.col(4)).unwrap_or_else(|e| panic!("{}: {e}", label(row)));
    }
}
