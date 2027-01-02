//! `findings.sh affected` (#1422): the languages whose findings the changed paths can move. The
//! workflow `findings.yml` runs one job for each.
// The script is a POSIX shell script.
#![cfg(unix)]

mod support {
    pub mod script;
}

use support::script;

const ALL: usize = 12;

fn affected(paths: &[&str]) -> Vec<String> {
    script::lines(&["crates/ward-parity/findings.sh", "affected"], paths)
}

#[test]
fn a_language_crate_affects_its_languages_alone() {
    assert_eq!(affected(&["crates/ward-lang-jvm/src/domain/flow/kotlin/guards.rs"]), ["java", "kotlin"]);
    assert_eq!(affected(&["crates/ward-lang-node/resources/rules/node/a.toml"]), ["typescript", "javascript"]);
    assert_eq!(affected(&["crates/ward-lang-openapi/src/lib.rs", "crates/ward-lang-android/src/lib.rs"]), ["android", "openapi"]);
    assert_eq!(affected(&["crates/ward-native-gates/src/lib.rs"]), ["secrets", "build"]);
    assert_eq!(affected(&["crates/ward-cli/resources/rules/secrets/a.toml"]), ["secrets"]);
}

#[test]
fn a_shared_part_affects_every_language() {
    for path in [
        "crates/ward-analysis-engine/src/lib.rs",
        "crates/ward-analysis-api/src/lib.rs",
        "crates/ward-frontend/src/lib.rs",
        "crates/ward-cli/src/domain/project.rs",
        "crates/a-new-crate/src/lib.rs",
        "Cargo.lock",
        "crates/ward-parity/src/findings/judge.rs",
        ".github/workflows/findings.yml",
    ] {
        assert_eq!(affected(&[path]).len(), ALL, "{path}");
    }
}

#[test]
fn what_no_binary_ships_and_what_both_analyse_affects_nothing() {
    assert!(affected(&[
        "README.md",
        "website/src/x.md",
        "testdata/rules/java/a/violating.java",
        "testdata/findings/intended/a.txt",
        "crates/ward-lang-jvm/tests/java_fixtures.rs",
        "crates/ward-parity/src/json.rs",
        ".github/workflows/rust.yml",
    ])
    .is_empty());
    assert!(affected(&[]).is_empty());
}
