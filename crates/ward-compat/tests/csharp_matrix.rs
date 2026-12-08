//! Runs each C# matrix cell through the real binary: `init`, the clean `check`, an untested class,
//! which must make `coverage` fail, then the seeded violations, which must make every selected gate
//! except `coverage`, `stryker-net` and `dotnet-build` fail, and a compile error, which must make
//! `dotnet-build` fail. Runs the rows of the SDK major `WARD_MATRIX_CSHARP` names, for the fixture
//! `WARD_MATRIX_FIXTURE` names when set; the SDK on the `PATH` must be that major.
#![forbid(unsafe_code)]

use std::path::PathBuf;
use ward_compat::csv::{self, Row};
use ward_compat::process::Env;
use ward_compat::project::Project;
use ward_compat::scenario::{self, Cleanup};
use ward_compat::{edits, testdata, tree};

const NOT_VIOLATED: [&str; 3] = ["coverage", "stryker-net", "dotnet-build"];
const PROJECTS: [&str; 2] = ["src/Shop/Shop.csproj", "tests/Shop.Tests/Shop.Tests.csproj"];

fn fixture(name: &str) -> PathBuf {
    testdata().join("fixtures/csharp-matrix").join(name)
}

fn matrix(name: &str) -> PathBuf {
    testdata().join("csharp-matrix").join(name)
}

#[test]
fn every_cell_inits_checks_and_catches_every_violation() {
    let Some(sdk) = ward_compat::selected("WARD_MATRIX_CSHARP") else { return };
    let rows = csv::load("csharp-matrix/cells.csv");
    let cells = csv::with_fixture(csv::with_value(&rows, 0, &sdk), 2, csv::fixture_filter().as_deref());
    scenario::run_cells(&sdk, &cells, |row| label(row), |row| run_cell(row));
}

fn label(row: &Row) -> String {
    format!("dotnet {} {} {}", row.col(0), row.col(1), row.col(2))
}

fn run_cell(row: &Row) {
    let (sdk, preset, name) = (row.col(0), row.col(1), row.col(2));
    let project = Project::new(&ward_compat::ward_binary(), Env::new());
    project.write("global.json", &edits::global_json(sdk));
    let version = project.run("dotnet", &["--version"]).stdout;
    assert!(version.starts_with(&format!("{sdk}.")), "the SDK on the PATH is {version}, not {sdk}");
    project.copy_in(&fixture(name));
    for file in PROJECTS {
        project.write(file, &edits::with_target_framework(&project.read(file), &format!("net{sdk}.0")));
    }
    // The formatter and the gates read .gitignore through Git, as they do in a real project.
    project.git_init();

    project.init(&["--preset", preset, "--integration", "none", "--yes"]);
    let restored = project.run("dotnet", &["tool", "restore"]);
    assert_eq!(restored.status, 0, "dotnet tool restore\n{}", restored.output());
    let (_, clean) = project.check();
    scenario::assert_clean(&clean);

    let untested = matrix("coverage").join(name);
    scenario::assert_untested_fails_coverage(&project, "coverage", &untested, &fixture(name), &["Line coverage", "is below"], Cleanup::Remove);
    tree::copy(&matrix("violations").join(name), project.dir());
    let (_, seeded) = project.check();
    scenario::assert_caught(&seeded, &scenario::gates_to_fail(&clean, &NOT_VIOLATED), &["FAILED"]);
    tree::copy(&matrix("violations").join(format!("{name}-compile-error")), project.dir());
    scenario::assert_caught(&project.check().1, &["dotnet-build".to_owned()], &["FAILED"]);
}

#[test]
fn every_row_names_a_fixture_with_its_violation_coverage_and_compile_error_trees() {
    for row in csv::load("csharp-matrix/cells.csv") {
        let name = row.col(2);
        for folder in [fixture(name), matrix("violations").join(name), matrix("violations").join(format!("{name}-compile-error")), matrix("coverage").join(name)] {
            assert!(folder.is_dir(), "{} of {}", folder.display(), label(&row));
        }
    }
    for file in PROJECTS {
        assert!(fixture("basic").join(file).is_file(), "{file}");
    }
}
