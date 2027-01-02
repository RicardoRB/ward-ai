//! The scopes of this repository's own `ward.toml`: which pushed files make the test gates run, and
//! which languages the `format` gate checks under the repository's `.editorconfig`.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use ward_cli::domain::partial::matches_pattern;

/// The gates whose tests read the shared test data and repository files; their lists stay equal.
const TEST_GATES: [&str; 3] = ["cargo-test", "rust-coverage", "cargo-mutants"];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ward_toml() -> toml::Table {
    fs::read_to_string(repository().join("ward.toml")).expect("ward.toml").parse().expect("ward.toml is TOML")
}

/// The `match` or `full` patterns of `checks.<check>.paths`.
fn patterns(config: &toml::Table, check: &str, key: &str) -> Vec<String> {
    config["checks"][check]["paths"]
        .get(key)
        .and_then(toml::Value::as_array)
        .map(|values| values.iter().filter_map(toml::Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

/// True when every test gate selects `path`, through `match` or `full`.
fn runs(path: &str) -> bool {
    let config = ward_toml();
    TEST_GATES.iter().all(|check| {
        ["match", "full"].iter().any(|key| patterns(&config, check, key).iter().any(|pattern| matches_pattern(pattern, path)))
    })
}

#[test]
fn a_push_without_code_skips_the_test_gates() {
    for path in ["CHANGELOG.md", "docs/performance/x.md", "website/src/pages/index.astro", "website/public/logo.svg"] {
        assert!(!runs(path), "{path} runs the test gates");
    }
}

#[test]
fn a_push_with_code_data_or_a_file_the_tests_read_runs_the_test_gates() {
    for path in [
        "crates/ward-cli/src/main.rs",
        "Cargo.toml",
        "crates/ward-cli/Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        "testdata/rules/a.txt",
        "crates/ward-cli/resources/rules/a.toml",
        "ward.toml",
        "ward-rules.toml",
        "crates/ward.toml",
        "crates/ward-rules.toml",
        "AGENTS.md",
        "compliance/sbom.json",
        ".claude/settings.json",
        ".opencode/plugins/ward-edit-write.js",
        // Read by the tests of crates/ward-cli: agent skills, plugin manifest, published schemas and
        // documentation pages, and the repository's .editorconfig.
        "skills/ward-init/SKILL.md",
        ".claude-plugin/plugin.json",
        ".editorconfig",
        "website/public/schemas/ward-rules.schema.json",
        "website/src/content/docs/commands/check.mdx",
        // Run by the tests of crates/ward-cli: the merge of the mutation shards.
        ".github/scripts/merge-mutants.sh",
        // Read by the packaging tests of crates/ward-cli.
        "packaging/render.sh",
        ".github/workflows/release.yml",
    ] {
        assert!(runs(path), "{path} does not run every test gate");
    }
}

#[test]
fn the_three_test_gates_select_the_same_files() {
    let config = ward_toml();
    let lists: Vec<(Vec<String>, Vec<String>)> =
        TEST_GATES.iter().map(|check| (patterns(&config, check, "match"), patterns(&config, check, "full"))).collect();
    assert!(!lists[0].0.is_empty());
    for (check, list) in TEST_GATES.iter().zip(&lists) {
        assert_eq!(list, &lists[0], "{check} selects other files than {}", TEST_GATES[0]);
    }
}

/// One unformatted file per language that the format gate covers.
const RAW_SAMPLES: [(&str, &str); 7] = [
    ("src/A.java", "class A{int x;}\n"),
    ("py/main.py", "def f(x):\n      return x\n"),
    ("web/app.ts", "const a:number=1\n"),
    ("web/app.js", "const b=2\n"),
    ("app/Main.kt", "package app\n\nclass Main {\nval x:Int=1\n}\n"),
    ("ios/App.swift", "struct App{let x:Int}\n"),
    ("rs/src/lib.rs", "fn f( ){let x=1;}\n"),
];

#[test]
fn every_language_is_checked_and_test_data_is_left_alone() {
    let project = std::env::temp_dir().join(format!("ward-repository-format-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project));
    let unformatted = RAW_SAMPLES.iter().copied().chain([
        ("testdata/fixture/Raw.java", "class Raw{int x;}\n"),
        ("crates/x/tests/fixtures/raw.py", "def f(x):\n      return x\n"),
    ]);
    for (path, text) in unformatted {
        let file = project.join(path);
        fs::create_dir_all(file.parent().expect("parent")).expect("dirs");
        fs::write(file, text).expect("write");
    }
    fs::copy(repository().join(".editorconfig"), project.join(".editorconfig")).expect(".editorconfig");

    let output = Command::new(env!("CARGO_BIN_EXE_ward")).args(["format", "--check", "-C"]).arg(&project).output().expect("ward runs");
    let report = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project));

    assert_eq!(output.status.code(), Some(1), "{report}");
    for (path, _) in RAW_SAMPLES {
        assert!(report.contains(path), "{path} is not checked: {report}");
    }
    assert!(!report.contains("testdata/") && !report.contains("tests/fixtures/"), "{report}");
    let globs = patterns(&ward_toml(), "format", "match");
    for extension in ["java", "py", "ts", "js", "kt", "swift", "rs"] {
        assert!(globs.iter().any(|glob| glob.contains(extension)), "the format gate selects no .{extension} file: {globs:?}");
    }
}

#[test]
fn ward_honors_no_project_suppressions_in_its_own_repository() {
    let read = |path: &str| -> toml::Table { fs::read_to_string(repository().join(path)).expect(path).parse().expect("TOML") };
    for (file, check) in [("ward.toml", "vulnerabilities"), ("crates/ward.toml", "ward")] {
        let honor = read(file)["checks"][check]["honor-suppressions"].as_bool();
        assert_eq!(honor, Some(false), "{file} check {check} must set honor-suppressions = false");
    }
}

#[test]
fn the_engine_and_every_language_crate_need_seventy_five_percent_of_their_changed_mutants_caught() {
    let config = ward_toml();
    let gate = &config["checks"]["cargo-mutants"];
    assert_eq!(gate["minimum"].as_integer(), Some(60), "the other packages keep 60%");
    let minimums = gate["minimums"].as_table().expect("checks.cargo-mutants.minimums");
    let mut packages = vec!["ward-analysis-engine".to_owned()];
    for entry in fs::read_dir(repository().join("crates")).expect("crates") {
        let name = entry.expect("entry").file_name().to_string_lossy().into_owned();
        if name.starts_with("ward-lang-") {
            packages.push(name);
        }
    }
    for package in packages {
        assert_eq!(minimums.get(&package).and_then(toml::Value::as_integer), Some(75), "{package}");
    }
}

/// #1257: a pull request that changes the presets, the catalog or the clean fixtures runs the Rust
/// workflow, which holds the clean-fixture test of the presets.
#[test]
fn the_rust_workflow_runs_for_the_files_that_decide_the_presets() {
    let workflow = fs::read_to_string(repository().join(".github/workflows/rust.yml")).expect("rust.yml");
    let trigger = workflow.lines().skip_while(|line| *line != "  pull_request:").nth(1).expect("the paths of pull_request");
    for path in ["crates/**", "testdata/presets/**", "testdata/catalog/**", "testdata/fixtures/**", ".github/scripts/**"] {
        assert!(trigger.contains(&format!("\"{path}\"")), "pull requests changing {path} do not run rust.yml: {trigger}");
    }
    assert!(workflow.contains("cargo test --locked -p ward-cli --test preset_clean_fixtures"), "rust.yml has no job for the clean fixtures of the presets");
}
