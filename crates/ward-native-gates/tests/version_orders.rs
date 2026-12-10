//! The version orders against the reference implementations: Maven `ComparableVersion`, the PyPA
//! `packaging` library and the npm `semver` package. Each fixture lists the sampled versions, a
//! `---` line, then one row per version of `<`, `=` or `>` against every version (as the
//! reference compared them).
use std::cmp::Ordering;
use std::fs;
use std::path::PathBuf;
use ward_native_gates::domain::dependency::Ecosystem;
use ward_native_gates::domain::vulnerability::for_ecosystem;

fn sign(ordering: Ordering) -> char {
    match ordering {
        Ordering::Less => '<',
        Ordering::Equal => '=',
        Ordering::Greater => '>',
    }
}

fn check(file: &str, ecosystem: Ecosystem) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/version-orders")
        .join(file);
    let text = fs::read_to_string(path).unwrap_or_default();
    let (versions, matrix) = text.split_once("---\n").unwrap_or_default();
    let versions: Vec<&str> = versions.lines().collect();
    let rows: Vec<&str> = matrix.lines().collect();
    assert!(!versions.is_empty());
    assert_eq!(rows.len(), versions.len(), "{file}: one row per version");
    let order = for_ecosystem(ecosystem);
    for (left, row) in versions.iter().zip(rows) {
        let expected: Vec<char> = row.chars().collect();
        for (right, want) in versions.iter().zip(expected) {
            let got = order.compare(left, right).map(sign);
            assert_eq!(got, Ok(want), "{file}: {left} against {right}");
        }
    }
}

#[test]
fn maven_order_matches_comparable_version() {
    check("maven.txt", Ecosystem::Maven);
}

#[test]
fn python_order_matches_packaging() {
    check("python.txt", Ecosystem::PyPi);
}

#[test]
fn semver_order_matches_the_npm_package() {
    check("semver.txt", Ecosystem::Npm);
}
