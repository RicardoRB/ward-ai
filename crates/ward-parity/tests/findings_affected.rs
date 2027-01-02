//! `findings.sh` (#1422): the languages whose findings the changed paths can move, one job of the
//! workflow `findings.yml` for each, and where it builds the two binaries.
// The script is a POSIX shell script.
#![cfg(unix)]

mod support {
    pub mod script;
}

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use support::script;

const ALL: usize = 12;

fn affected(paths: &[&str]) -> Vec<String> {
    script::lines(&["crates/ward-parity/findings.sh", "affected"], paths)
}

#[test]
fn a_language_crate_affects_its_languages_alone() {
    assert_eq!(affected(&["crates/ward-lang-jvm/src/domain/flow/kotlin/guards.rs"]), ["java", "kotlin"]);
    assert_eq!(affected(&["crates/ward-lang-node/resources/rules/node/a.toml"]), ["typescript", "javascript"]);
    assert_eq!(affected(&["crates/ward-frontend-node/src/infrastructure/typescript/calls.rs"]), ["typescript", "javascript"]);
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
        "crates/ward-frontend-core/src/lib.rs",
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

/// A `cargo` that only notes where it was run and into which target it built.
const FAKE_CARGO: &str = r#"#!/bin/sh
echo "$PWD|$CARGO_TARGET_DIR" >>"$BUILDS"
mkdir -p "$CARGO_TARGET_DIR/compare"
for program in ward ward-parity; do
  printf '#!/bin/sh\n' >"$CARGO_TARGET_DIR/compare/$program"
  chmod +x "$CARGO_TARGET_DIR/compare/$program"
done
"#;

fn git(repository: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=a", "-c", "user.email=a@b", "-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(repository)
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?}");
}

#[test]
fn no_two_source_directories_build_into_one_target_directory() {
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join("findings-targets");
    if scratch.exists() {
        fs::remove_dir_all(&scratch).expect("clean");
    }
    let repository = scratch.join("repository");
    fs::create_dir_all(&repository).expect("repository");
    git(&repository, &["init", "--quiet"]);
    git(&repository, &["commit", "--quiet", "--allow-empty", "-m", "first"]);
    git(&repository, &["commit", "--quiet", "--allow-empty", "-m", "second"]);
    let cargo = scratch.join("cargo");
    fs::write(&cargo, FAKE_CARGO).expect("cargo");
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).expect("executable");
    let builds = scratch.join("builds");
    let path = format!("{}:{}", scratch.display(), std::env::var("PATH").expect("PATH"));

    // A commit against a commit, then the working copy against a commit, with one cache.
    for args in [&["python", "--base", "HEAD~1", "--head", "HEAD"][..], &["python", "--base", "HEAD~1"]] {
        let status = Command::new("sh")
            .arg(script::root().join("crates/ward-parity/findings.sh"))
            .args(args)
            .current_dir(&repository)
            .env("PATH", &path)
            .env("BUILDS", &builds)
            .env("WARD_FINDINGS_DIR", scratch.join("cache"))
            .status()
            .expect("sh");
        assert!(status.success(), "{args:?}");
    }

    let mut sources: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for line in fs::read_to_string(&builds).expect("builds").lines() {
        let (source, target) = line.split_once('|').expect("source|target");
        sources.entry(target.to_owned()).or_default().insert(source.to_owned());
    }
    assert!(sources.len() >= 2, "{sources:?}");
    assert!(sources.values().all(|of_target| of_target.len() == 1), "{sources:?}");
}
