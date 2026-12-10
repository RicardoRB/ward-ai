//! Both compatibility catalogs, offline: one version per tool for each JDK, and every version
//! selected by at least one Java matrix cell, so every pinned version runs in CI.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use ward_cli::domain::init::compatibility::{Candidate, GRADLE_CATALOG, MAVEN_CATALOG};

/// One message per pair of rows of one tool whose JDK ranges share a JDK.
fn overlaps(catalog: &[Candidate]) -> Vec<String> {
    let mut found = Vec::new();
    for (index, first) in catalog.iter().enumerate() {
        for second in catalog[index + 1..].iter().filter(|second| second.tool == first.tool) {
            let shared = first.minimum_jdk.max(second.minimum_jdk);
            if shared <= first.maximum_jdk.min(second.maximum_jdk) {
                found.push(format!("{} {} and {} both run on JDK {shared}", first.tool, first.version, second.version));
            }
        }
    }
    found
}

/// The `tool version` of every row whose range holds no JDK of `jdks`.
fn unused(catalog: &[Candidate], jdks: &BTreeSet<u32>) -> Vec<String> {
    catalog.iter().filter(|row| !jdks.iter().any(|jdk| row.runs_on(*jdk))).map(|row| format!("{} {}", row.tool, row.version)).collect()
}

/// The JDKs of the Java matrix cells of `build_tool`.
fn matrix_jdks(build_tool: &str) -> BTreeSet<u32> {
    let cells = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/java-matrix/cells.csv");
    let text = fs::read_to_string(&cells).unwrap_or_else(|error| panic!("{}: {error}", cells.display()));
    let jdks: BTreeSet<u32> = text.lines().skip(1).map(|row| row.split(',').collect::<Vec<_>>()).filter(|columns| columns.len() > 1 && columns[1] == build_tool).map(|columns| columns[0].parse().unwrap_or_else(|_| panic!("JDK of {columns:?}"))).collect();
    assert!(!jdks.is_empty(), "no {build_tool} cell in {}", cells.display());
    jdks
}

fn row(tool: &'static str, version: &'static str, minimum_jdk: u32, maximum_jdk: u32) -> Candidate {
    Candidate { tool, version, minimum_jdk, maximum_jdk, minimum_build_tool: "7.1" }
}

#[test]
fn each_tool_has_disjoint_jdk_ranges() {
    assert_eq!(overlaps(&MAVEN_CATALOG), Vec::<String>::new());
    assert_eq!(overlaps(&GRADLE_CATALOG), Vec::<String>::new());
}

#[test]
fn overlapping_ranges_are_rejected_naming_the_tool_and_both_versions() {
    let catalog = [row("spotbugs", "4.8.6", 8, 17), row("spotbugs", "4.9.7", 11, 25), row("pmd", "7.0.0", 8, 25)];
    assert_eq!(overlaps(&catalog), ["spotbugs 4.8.6 and 4.9.7 both run on JDK 11"]);
}

#[test]
fn every_maven_version_is_selected_by_a_matrix_cell() {
    assert_eq!(unused(&MAVEN_CATALOG, &matrix_jdks("maven")), Vec::<String>::new());
}

#[test]
fn every_gradle_version_is_selected_by_a_matrix_cell() {
    assert_eq!(unused(&GRADLE_CATALOG, &matrix_jdks("gradle")), Vec::<String>::new());
}

#[test]
fn an_unused_catalog_version_is_named() {
    assert_eq!(unused(&[row("pmd", "7.17.0", 12, 16)], &BTreeSet::from([8, 11, 17])), ["pmd 7.17.0"]);
}
