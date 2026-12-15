//! The pull-request corpus job runs only the corpora and rules a change can affect: `affected.sh` maps
//! the changed paths to `<corpus> <rule ids or *>` lines, and the `corpus-changed` job of
//! `.github/workflows/rust.yml` runs the same matrix rows as the release `corpus` job.
// The script is a POSIX shell script.
#![cfg(unix)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn affected(paths: &[&str]) -> Vec<String> {
    let mut child = Command::new("sh")
        .arg("testdata/corpus/affected.sh")
        .current_dir(root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("sh");
    child.stdin.take().expect("stdin").write_all(paths.join("\n").as_bytes()).expect("paths");
    let output = child.wait_with_output().expect("output");
    assert!(output.status.success());
    String::from_utf8(output.stdout).expect("utf-8").lines().map(str::to_owned).collect()
}

fn first_id(path: &str) -> String {
    let text = fs::read_to_string(root().join(path)).expect("rule file");
    let line = text.lines().find(|line| line.starts_with("id = \"ward:")).expect("an id");
    line.trim_start_matches("id = \"").split('"').next().expect("id").to_owned()
}

#[test]
fn a_change_with_no_rule_or_corpus_file_affects_nothing() {
    assert!(affected(&["README.md", "website/src/x.md", "crates/ward-cli/src/domain/project.rs", "crates/ward-lang-python/tests/python_fixtures/rules.rs"]).is_empty());
    assert!(affected(&[]).is_empty());
}

#[test]
fn a_changed_rule_file_names_its_rule_ids_and_its_corpus() {
    let file = "crates/ward-lang-python/resources/rules/python/bugbear.toml";
    let found = affected(&[file]);
    assert_eq!(found.len(), 1);
    let (corpus, ids) = found[0].split_once(' ').expect("two fields");
    assert_eq!(corpus, "python");
    assert!(ids.split(',').all(|id| id.starts_with("ward:python/")));
    assert!(ids.contains(&first_id(file)));
}

#[test]
fn a_typescript_rule_runs_its_corpus_and_the_node_corpora() {
    let relative = "crates/ward-lang-node/resources/rules/node/angular.toml";
    let found = affected(&[relative]);
    let corpora: Vec<&str> = found.iter().map(|line| line.split(' ').next().expect("corpus")).collect();
    assert_eq!(corpora, ["node", "typescript"]);
    assert!(found.iter().all(|line| !line.ends_with(" *")));
}

#[test]
fn a_check_taint_spec_or_modifier_table_means_every_rule_of_its_language() {
    assert_eq!(affected(&["crates/ward-lang-swift/src/domain/checks/x.rs"]), ["swift *"]);
    assert_eq!(affected(&["crates/ward-lang-jvm/resources/taint/java/x.toml"]), ["java *", "kotlin *"]);
    assert_eq!(affected(&["crates/ward-lang-jvm/resources/rules/modifiers/java.toml"]), ["java *", "kotlin *"]);
    assert_eq!(affected(&["crates/ward-lang-rust/tests/rust_fixtures/corpus.rs"]), ["rust *"]);
}

#[test]
fn a_semgrep_derived_rule_file_is_never_opened_and_means_every_rule_of_its_language() {
    assert_eq!(affected(&["crates/ward-lang-python/resources/rules/python/semgrep-none.toml"]), ["python *"]);
}

#[test]
fn an_engine_frontend_or_api_change_means_every_rule_of_every_language() {
    let all = ["python *", "java *", "swift *", "node *", "kotlin *", "csharp *", "typescript *", "javascript *", "rust *"];
    for path in ["crates/ward-analysis-engine/src/domain/rule.rs", "crates/ward-frontend/src/lib.rs", "crates/ward-analysis-api/src/lib.rs", "testdata/corpus/archives.txt"] {
        assert_eq!(affected(&[path]), all, "{path}");
    }
}

#[test]
fn a_committed_report_runs_its_own_corpus_and_a_deleted_rule_file_runs_nothing() {
    assert_eq!(affected(&["testdata/benchmark/got-report.txt", "testdata/benchmark/kotlin-corpus-labels.txt"]), ["node *", "kotlin *"]);
    assert!(affected(&["crates/ward-lang-java/resources/rules/gone.toml", "crates/ward-lang-python/resources/rules/python/removed.toml"]).is_empty());
}

#[test]
fn ids_of_several_changed_files_are_merged_and_a_wide_change_absorbs_them() {
    let one = "crates/ward-lang-python/resources/rules/python/bugbear.toml";
    let two = "crates/ward-lang-python/resources/rules/python/pylint.toml";
    let merged = affected(&[one, two]);
    assert_eq!(merged.len(), 1);
    assert!(merged[0].contains(&first_id(one)) && merged[0].contains(&first_id(two)));
    assert_eq!(affected(&[one, "crates/ward-lang-python/src/lib.rs"]), ["python *"]);
}

/// The pull-request job repeats the matrix of the release job: a language added to one is added to both.
#[test]
fn the_pull_request_corpus_job_has_the_matrix_of_the_release_job() {
    let workflow = fs::read_to_string(root().join(".github/workflows/rust.yml")).expect("workflow");
    let rows = |job: &str| -> String {
        let body = workflow.split(&format!("\n  {job}:\n")).nth(1).unwrap_or_else(|| panic!("job {job}"));
        let matrix = body.split("        include:\n").nth(1).expect("matrix");
        matrix.split("\n    env:").next().expect("end").to_owned()
    };
    assert_eq!(rows("corpus"), rows("corpus-changed"));
}
