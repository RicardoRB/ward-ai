//! Runs each Java matrix cell through the real binary on the cell's JDK: `init`, the clean
//! `check`, the seeded violations, which must fail every configured gate except `compile`,
//! `coverage` and `mutation`, a compile error, which must fail `compile`, and an untested class,
//! which must fail `coverage`. Runs the rows of the JDK `WARD_MATRIX_JAVA` names, whose home is
//! `WARD_MATRIX_JAVA_HOME`; Maven, Gradle and every gate run on that JDK.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use ward_compat::csv::{self, Row};
use ward_compat::process::{self, Env};
use ward_compat::project::Project;
use ward_compat::scenario;
use ward_compat::{edits, gates, testdata, tree};

const LAYERS: &str = "ward:architecture/layers";
/// The controller that imports a repository directly, which the layered style forbids.
const LAYER_VIOLATION: &str = "src/main/java/demo/controller/DirectController.java";

fn fixtures() -> PathBuf {
    testdata().join("fixtures/java-matrix")
}

fn violations() -> PathBuf {
    testdata().join("java-matrix/violations")
}

#[test]
fn every_cell_inits_checks_and_catches_every_violation() {
    let Some(jdk) = ward_compat::selected("WARD_MATRIX_JAVA") else { return };
    let home = ward_compat::selected("WARD_MATRIX_JAVA_HOME").expect("WARD_MATRIX_JAVA_HOME names the JDK home");
    let rows = csv::load("java-matrix/cells.csv").expect("load");
    let cells = csv::with_fixture(csv::with_value(&rows, 0, &jdk), 4, csv::fixture_filter().as_deref());
    scenario::run_cells(&jdk, &cells, |row| label(row), |row| run_cell(row, Path::new(&home)));
}

fn label(row: &Row) -> String {
    format!("jdk {} {} {} {} {}", row.col(0), row.col(1), row.col(2), row.col(3), row.col(4))
}

/// Ward, Maven, Gradle and the gates run on the cell's JDK.
fn jdk_env(home: &Path) -> Env {
    Env::from([
        ("JAVA_HOME".to_owned(), home.to_string_lossy().into_owned()),
        ("PATH".to_owned(), process::path_with_first(&home.join("bin")).expect("path_with_first")),
    ])
}

fn copy_fixture(project: &Project, jdk: u32, build: &str, fixture: &str) {
    for folder in gates::java_fixture_folders(jdk, build, fixture) {
        project.copy_in(&fixtures().join(folder)).expect("copy_in");
    }
    for file in tree::files(project.dir()).expect("files").into_iter().filter(|f| f.components().count() == 1) {
        let name = file.to_string_lossy().into_owned();
        let text = std::fs::read_to_string(project.path(&name)).unwrap_or_default();
        if text.contains("@RELEASE@") {
            project.write(&name, &edits::with_release(&text, jdk)).expect("write");
        }
    }
}

fn run_cell(row: &Row, home: &Path) {
    let jdk: u32 = row.col(0).parse().expect("a JDK major");
    let (build_tool, dsl, preset, fixture) = (row.col(1), row.col(2), row.col(3), row.col(4));
    let build = if build_tool == "maven" { "maven".to_owned() } else { format!("gradle-{dsl}") };
    let project = Project::new(&ward_compat::ward_binary().expect("ward_binary"), jdk_env(home)).expect("new");
    copy_fixture(&project, jdk, &build, fixture);
    project.git_init().expect("git_init");
    let init = project.init(&["--preset", preset, "--yes"]).expect("init");
    let doctor = project.ward(&["doctor"]).expect("ward").stdout;
    assert_eq!(gates::doctor_jdk(&doctor), Some(jdk.to_string()), "Wrong runtime: the cell needs JDK {jdk}\n{doctor}");
    let configured = gates::configured_gates(&project.read("ward.toml").expect("read"));
    assert_eq!(gates::unexplained_omissions(preset, &configured, &init.stdout), Vec::<String>::new(), "unexplained missing gates\n{}", init.stdout);
    commit_all(&project);

    let (_, clean) = project.check().expect("check");
    let ran: BTreeSet<&str> = clean.names().into_iter().collect();
    assert_eq!(ran, configured.iter().map(String::as_str).collect::<BTreeSet<_>>(), "checked gates");
    scenario::assert_clean(&clean);
    assert!(!clean.raw.contains(LAYERS), "engine layer findings, clean\n{}", clean.raw);

    seed(&project, build_tool, fixture);
    let (_, seeded) = project.check().expect("check");
    if fixture.is_empty() {
        assert!(seeded.raw.contains(LAYERS) && seeded.raw.contains(LAYER_VIOLATION), "{LAYERS} on {LAYER_VIOLATION}\n{}", seeded.raw);
    }
    let expected: Vec<String> = gates::java_seeded_gates(&configured, fixture).into_iter().collect();
    scenario::assert_caught(&seeded, &expected, &["FAILED"]);

    reset(&project);
    project.copy_in(&violations().join(gates::java_compile_error(fixture))).expect("copy_in");
    scenario::assert_caught(&project.check().expect("check").1, &["compile".to_owned()], &["FAILED"]);

    reset(&project);
    assert_untested_class_fails_coverage(&project, fixture);
}

fn commit_all(project: &Project) {
    for args in [vec!["add", "-A"], vec!["-c", "user.name=ward", "-c", "user.email=ward@example.invalid", "-c", "commit.gpgsign=false", "commit", "-qm", "init"]] {
        let run = project.run("git", &args).expect("run");
        assert_eq!(run.status, 0, "git {args:?}\n{}", run.output());
    }
}

/// Drops every seeded file and edit, back to the committed clean project.
fn reset(project: &Project) {
    for args in [["checkout", "-q", "."], ["clean", "-qfd", "."]] {
        let run = project.run("git", &args).expect("run");
        assert_eq!(run.status, 0, "git {args:?}\n{}", run.output());
    }
}

fn assert_untested_class_fails_coverage(project: &Project, fixture: &str) {
    project.copy_in(&violations().join(gates::java_coverage_violation(fixture))).expect("copy_in");
    let (run, report) = project.check().expect("check");
    assert_eq!(report.status("coverage"), Some("FAILED"), "coverage with an untested class\n{}", run.stdout);
    assert!(run.stdout.contains("Line coverage") && run.stdout.contains("is below"), "coverage finding\n{}", run.stdout);
}

/// The common Java violations, and for Maven a dynamic version for `build-policy` and a version
/// conflict for the dependency rules; a named fixture brings its own violations.
fn seed(project: &Project, build_tool: &str, fixture: &str) {
    if !fixture.is_empty() {
        project.copy_in(&violations().join(fixture)).expect("copy_in");
        return;
    }
    project.copy_in(&violations().join("common")).expect("copy_in");
    if build_tool == "maven" {
        let snippet = ["dependency.xml", "convergence.xml"]
            .map(|file| std::fs::read_to_string(violations().join("maven").join(file)).expect("a violation snippet"))
            .concat();
        project.write("pom.xml", &edits::with_maven_dependencies(&project.read("pom.xml").expect("read"), &snippet)).expect("write");
    } else {
        seed_gradle(project);
    }
}

fn seed_gradle(project: &Project) {
    let kotlin = project.path("build.gradle.kts").exists();
    let script = if kotlin { "build.gradle.kts" } else { "build.gradle" };
    project.write(script, &edits::with_dynamic_gradle_dependency(&project.read(script).expect("read"), kotlin)).expect("write");
}

#[test]
fn every_row_names_fixture_folders_and_violation_trees_that_exist() {
    for row in csv::load("java-matrix/cells.csv").expect("load") {
        let jdk: u32 = row.col(0).parse().expect("a JDK major");
        let build = if row.col(1) == "maven" { "maven".to_owned() } else { format!("gradle-{}", row.col(2)) };
        let fixture = row.col(4);
        for folder in gates::java_fixture_folders(jdk, &build, fixture) {
            assert!(fixtures().join(&folder).is_dir(), "{folder} of {}", label(&row));
        }
        for folder in [gates::java_compile_error(fixture), gates::java_coverage_violation(fixture), if fixture.is_empty() { "common".to_owned() } else { fixture.to_owned() }] {
            assert!(violations().join(&folder).is_dir(), "violations/{folder} of {}", label(&row));
        }
    }
}

#[test]
fn every_jdk_of_the_cells_has_a_gradle_version() {
    let gradle = csv::load("java-matrix/jdks.csv").expect("load");
    for row in csv::load("java-matrix/cells.csv").expect("load") {
        assert_eq!(csv::with_value(&gradle, 0, row.col(0)).len(), 1, "jdks.csv row for JDK {}", row.col(0));
    }
}
