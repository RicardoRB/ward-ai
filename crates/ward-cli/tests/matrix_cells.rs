//! The committed rows of the compatibility matrices under `testdata/*-matrix`, checked offline so
//! that a dropped row, a missing fixture or a cell without its seeded files cannot go unnoticed.
//! The drivers that run the cells need the real toolchains; these checks need none.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn testdata(relative: &str) -> PathBuf {
    repository().join("testdata").join(relative)
}

/// The data rows of a matrix CSV, without the header and blank lines.
fn rows(csv: &str) -> Vec<String> {
    let path = testdata(csv);
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.lines().skip(1).filter(|line| !line.trim().is_empty()).map(str::to_owned).collect()
}

/// The value at `index` of a CSV row, or empty when the row omits that column.
fn column(row: &str, index: usize) -> &str {
    row.split(',').nth(index).unwrap_or("")
}

fn sorted(items: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut items: Vec<String> = items.into_iter().collect();
    items.sort();
    items
}

fn assert_dir(path: &Path, what: &str) {
    assert!(path.is_dir(), "{what}: {} is not a directory", path.display());
}

// Java

fn java_rows() -> Vec<String> {
    rows("java-matrix/cells.csv")
}

fn java_rows_ending_with(suffix: &str) -> Vec<String> {
    java_rows().into_iter().filter(|row| row.ends_with(suffix)).collect()
}

const JAVA_LTS: [&str; 5] = ["8", "11", "17", "21", "25"];

#[test]
fn java_strict_cells_cover_every_lts_on_maven_and_gradle_groovy() {
    let strict = java_rows_ending_with(",strict,");
    for jdk in JAVA_LTS {
        for cell in [format!("{jdk},maven,,strict,"), format!("{jdk},gradle,groovy,strict,")] {
            assert!(strict.contains(&cell), "missing cell {cell}");
        }
    }
}

#[test]
fn java_kotlin_dsl_and_standard_cells_are_the_oldest_and_newest_jdk() {
    let kotlin_dsl = java_rows_ending_with(",").into_iter().filter(|row| row.contains(",kotlin,"));
    assert_eq!(sorted(kotlin_dsl), ["25,gradle,kotlin,strict,", "8,gradle,kotlin,strict,"]);
    assert_eq!(
        sorted(java_rows_ending_with(",standard,")),
        ["25,gradle,groovy,standard,", "25,maven,,standard,", "8,gradle,groovy,standard,", "8,maven,,standard,"]
    );
}

#[test]
fn java_kotlin_source_cells_run_on_maven_and_kotlin_dsl_for_jdk_17_and_21() {
    assert_eq!(
        sorted(java_rows_ending_with(",kotlin-basic")),
        [
            "17,gradle,kotlin,strict,kotlin-basic",
            "17,maven,,strict,kotlin-basic",
            "21,gradle,kotlin,strict,kotlin-basic",
            "21,maven,,strict,kotlin-basic",
        ]
    );
}

#[test]
fn every_java_matrix_jdk_has_a_gradle_version() {
    let mapped: BTreeSet<String> = rows("java-matrix/jdks.csv").iter().map(|row| column(row, 0).to_owned()).collect();
    for row in java_rows() {
        assert!(mapped.contains(column(&row, 0)), "jdks.csv has no Gradle version for the JDK of {row}");
    }
}

// Node

const NODE_FIXTURES: [&str; 3] = ["typescript", "javascript-esm", "javascript-commonjs"];
const NODE_FIXTURE: usize = 1;
const NODE_PACKAGES: usize = 3;

fn node_rows() -> Vec<String> {
    rows("node-matrix/cells.csv")
}

fn node_rows_ending_with(suffix: &str) -> Vec<String> {
    node_rows().into_iter().filter(|row| row.ends_with(suffix)).collect()
}

/// The packages the rows of `fixture` pin, space-separated in the last column.
fn node_packages(fixture: &str) -> Vec<String> {
    node_rows()
        .iter()
        .filter(|row| column(row, NODE_FIXTURE) == fixture)
        .flat_map(|row| column(row, NODE_PACKAGES).split_whitespace().map(str::to_owned).collect::<Vec<_>>())
        .collect()
}

/// The Angular majors init supports, read from the compatibility table of Node init so that a new
/// major without its cells and fixture fails here.
// shortcut: reads the private table from the source text; expose it if init gains a public accessor.
fn angular_majors() -> Vec<String> {
    let source = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/infrastructure/init/node/catalog.rs")).expect("catalog.rs");
    let table = source.lines().find(|line| line.starts_with("const ANGULAR_RELEASES")).expect("ANGULAR_RELEASES table");
    let rows = table.split_once('=').expect("table value").1;
    let majors: Vec<String> = rows.split("(\"").skip(1).filter_map(|row| row.split('"').next()).map(str::to_owned).collect();
    assert!(!majors.is_empty(), "no Angular major in {table}");
    majors
}

#[test]
fn node_strict_cells_cover_every_plain_fixture_on_node_22_and_24() {
    let plain = node_rows_ending_with(",strict,").into_iter().filter(|row| NODE_FIXTURES.contains(&column(row, NODE_FIXTURE)));
    let expected = ["22", "24"].iter().flat_map(|node| NODE_FIXTURES.iter().map(move |fixture| format!("{node},{fixture},strict,")));
    assert_eq!(sorted(plain), sorted(expected));
}

#[test]
fn node_framework_cells_run_strict_on_node_24() {
    let rows = node_rows();
    for cell in ["24,nextjs,strict,", "24,vite-react,strict,", "24,nestjs,strict,", "24,express,strict,", "24,angular-21,strict,", "24,angular-22,strict,"] {
        assert!(rows.iter().any(|row| row == cell), "missing cell {cell}");
    }
}

#[test]
fn node_standard_cells_are_typescript_on_node_22() {
    assert_eq!(sorted(node_rows_ending_with(",standard,")), ["22,angular-21,standard,", "22,angular-22,standard,", "22,typescript,standard,"]);
}

#[test]
fn every_supported_angular_major_has_its_fixture_and_both_matrix_cells() {
    let majors = angular_majors();
    let angular = node_rows().into_iter().filter(|row| column(row, NODE_FIXTURE).starts_with("angular-"));
    let expected = majors.iter().flat_map(|major| [format!("22,angular-{major},standard,"), format!("24,angular-{major},strict,")]);
    assert_eq!(sorted(angular), sorted(expected));
    for major in &majors {
        let fixture = testdata(&format!("fixtures/node-matrix/angular-{major}"));
        assert_dir(&fixture, "Angular fixture");
        let manifest = fs::read_to_string(fixture.join("package.json")).expect("package.json");
        assert!(manifest.contains(&format!("\"@angular/core\": \"^{major}.")), "angular-{major} declares another @angular/core");
    }
}

#[test]
fn node_astro_cells_cover_every_required_version() {
    let declared = node_packages("astro");
    for package in ["astro@7.3.8", "typescript@5.0.4", "@astrojs/check@0.9.12"] {
        assert!(declared.iter().any(|entry| entry == package), "no astro cell pins {package}");
    }
    let astro: Vec<String> = node_rows().into_iter().filter(|row| column(row, NODE_FIXTURE) == "astro").collect();
    // The Node 24 row without packages covers the fixture's own astro and the pinned checker.
    assert!(astro.iter().any(|row| row == "24,astro,strict,"), "no unpinned Node 24 astro cell");
    assert!(astro.iter().any(|row| column(row, 0) == "22.12"), "no Node 22.12 astro cell");
}

#[test]
fn node_svelte_cells_cover_every_required_version() {
    let declared = node_packages("svelte");
    for package in ["svelte-check@4.7.6", "svelte-check@4.7.7", "typescript@6.0.3", "vitest@4.1.11"] {
        assert!(declared.iter().any(|entry| entry == package), "no svelte cell pins {package}");
    }
    assert!(declared.iter().all(|entry| !entry.starts_with("typescript@5")), "a svelte cell pins TypeScript 5: {declared:?}");
    let svelte: Vec<String> = node_rows().into_iter().filter(|row| column(row, NODE_FIXTURE) == "svelte").collect();
    for node in ["22.17", "24"] {
        assert!(svelte.iter().any(|row| column(row, 0) == node), "no Node {node} svelte cell");
    }
    assert!(svelte.iter().any(|row| column(row, 0) == "24" && column(row, 2) == "strict"), "no strict Node 24 svelte cell");
}

#[test]
fn node_turborepo_cell_runs_strict_on_node_24_with_its_fixture_and_violations() {
    assert!(node_rows().iter().any(|row| row == "24,turborepo,strict,"));
    assert_dir(&testdata("fixtures/node-matrix/turborepo"), "turborepo fixture");
    assert_dir(&testdata("node-matrix/violations/turborepo"), "turborepo violations");
}

// Python

const PYTHON_VERSIONS: [&str; 4] = ["3.11", "3.12", "3.13", "3.14"];
const PYTHON_MANAGERS: [&str; 3] = ["uv", "poetry", "pip"];

#[test]
fn every_python_version_has_a_strict_cell_for_every_manager() {
    let rows = rows("python-matrix/cells.csv");
    for version in PYTHON_VERSIONS {
        for manager in PYTHON_MANAGERS {
            let prefix = format!("{version},{manager},strict,");
            assert!(rows.iter().any(|row| row.starts_with(&prefix)), "no strict cell for Python {version} on {manager}");
        }
    }
}

#[test]
fn every_python_manager_has_a_standard_cell_on_the_newest_version() {
    let rows = rows("python-matrix/cells.csv");
    for manager in PYTHON_MANAGERS {
        let prefix = format!("3.14,{manager},standard,");
        assert!(rows.iter().any(|row| row.starts_with(&prefix)), "no standard cell on 3.14 for {manager}");
    }
}

#[test]
fn every_python_row_names_a_fixture_that_exists() {
    for row in rows("python-matrix/cells.csv") {
        assert_dir(&testdata(&format!("fixtures/python-matrix/{}", column(&row, 3))), &format!("fixture of {row}"));
    }
}

// Rust

const RUST_TOOLCHAINS: [&str; 2] = ["stable", "1.85"];

#[test]
fn every_rust_toolchain_has_a_strict_cell_for_both_editions() {
    let rows = rows("rust-matrix/cells.csv");
    for toolchain in RUST_TOOLCHAINS {
        for edition in ["2021", "2024"] {
            let cell = format!("{toolchain},{edition},strict,basic");
            assert!(rows.contains(&cell), "missing cell {cell}");
        }
    }
}

#[test]
fn every_rust_toolchain_has_a_standard_cell() {
    let rows = rows("rust-matrix/cells.csv");
    for toolchain in RUST_TOOLCHAINS {
        assert!(rows.iter().any(|row| column(row, 0) == toolchain && column(row, 2) == "standard"), "no standard cell for {toolchain}");
    }
}

#[test]
fn every_rust_row_names_a_fixture_with_its_violations_and_untested_module() {
    for row in rows("rust-matrix/cells.csv") {
        let fixture = column(&row, 3);
        let manifest = testdata(&format!("fixtures/rust-matrix/{fixture}/Cargo.toml"));
        assert!(manifest.is_file(), "fixture of {row}: {} is missing", manifest.display());
        assert_dir(&testdata(&format!("rust-matrix/violations/{fixture}")), &format!("violations of {row}"));
        assert_dir(&testdata(&format!("rust-matrix/coverage/{fixture}")), &format!("coverage of {row}"));
    }
}

// Swift

const SWIFT_REQUIRED: [&str; 10] = [
    "26.0.1,swiftpm,standard",
    "26.0.1,xcode,standard",
    "26.6,swiftpm,strict",
    "26.6,xcode,strict",
    "27.0,swiftpm,strict",
    "27.0,xcode,strict",
    "27.1,swiftpm,strict",
    "27.1,xcode,strict",
    "27.2,swiftpm,strict",
    "27.2,xcode,strict",
];

/// Each required `xcode,buildtool,preset` that no row starts with.
fn swift_missing(rows: &[String]) -> Vec<&'static str> {
    SWIFT_REQUIRED.into_iter().filter(|required| !rows.iter().any(|row| row.starts_with(&format!("{required},")))).collect()
}

#[test]
fn every_required_swift_row_is_present() {
    assert_eq!(swift_missing(&rows("swift-matrix/cells.csv")), Vec::<&str>::new());
}

#[test]
fn a_missing_required_swift_row_is_named() {
    let without: Vec<String> = rows("swift-matrix/cells.csv").into_iter().filter(|row| !row.starts_with("26.6,xcode,strict,")).collect();
    assert_eq!(swift_missing(&without), ["26.6,xcode,strict"]);
}

#[test]
fn every_swift_row_names_a_fixture_with_violations() {
    for row in rows("swift-matrix/cells.csv") {
        let fixture = column(&row, 3);
        assert_dir(&testdata(&format!("fixtures/swift-matrix/{fixture}")), &format!("fixture of {row}"));
        assert_dir(&testdata(&format!("swift-matrix/violations/{fixture}")), &format!("violations of {row}"));
    }
}

#[test]
fn every_swift_cell_xcode_has_a_runner() {
    let runners: BTreeSet<String> = rows("swift-matrix/xcodes.csv").iter().map(|row| column(row, 0).to_owned()).collect();
    for row in rows("swift-matrix/cells.csv") {
        assert!(runners.contains(column(&row, 0)), "xcodes.csv has no runner for the Xcode of {row}");
    }
}

// C#

#[test]
fn every_supported_dotnet_sdk_has_a_strict_cell() {
    let rows = rows("csharp-matrix/cells.csv");
    for sdk in ["8", "9", "10"] {
        let cell = format!("{sdk},strict,basic");
        assert!(rows.contains(&cell), "missing cell {cell}");
    }
}

#[test]
fn the_oldest_and_newest_dotnet_sdk_have_a_standard_cell() {
    let rows = rows("csharp-matrix/cells.csv");
    for cell in ["8,standard,basic", "10,standard,basic"] {
        assert!(rows.iter().any(|row| row == cell), "missing cell {cell}");
    }
}

#[test]
fn every_csharp_row_names_a_fixture_with_its_seeded_files() {
    for row in rows("csharp-matrix/cells.csv") {
        let fixture = column(&row, 2);
        assert_dir(&testdata(&format!("fixtures/csharp-matrix/{fixture}")), &format!("fixture of {row}"));
        for folder in ["violations", "coverage"] {
            assert_dir(&testdata(&format!("csharp-matrix/{folder}/{fixture}")), &format!("{folder} of {row}"));
        }
        assert_dir(&testdata(&format!("csharp-matrix/violations/{fixture}-compile-error")), &format!("compile error of {row}"));
    }
}
