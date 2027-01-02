//! The script the CI summary job runs as the command of the cargo-mutants gate: it merges the outcomes
//! of the shards. Skipped when `sh` or `jq` is not installed.

use std::fs;
use std::path::Path;
use std::process::Command;

fn available(tool: &str) -> bool {
    Command::new(tool).arg("--version").output().is_ok()
}

fn shard(root: &Path, number: u32, summaries: &[(&str, &str, &str)]) {
    let directory = root.join(format!("mutants-shard-{number}"));
    fs::create_dir_all(&directory).expect("shard");
    let items: Vec<String> = summaries
        .iter()
        .map(|(package, name, summary)| format!(r#"{{"scenario":{{"Mutant":{{"name":"{name}","package":"{package}"}}}},"summary":"{summary}"}}"#))
        .collect();
    fs::write(directory.join("outcomes.json"), format!(r#"{{"outcomes":[{}]}}"#, items.join(","))).expect("outcomes");
}

fn merge(root: &Path, full: &str) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/scripts/merge-mutants.sh");
    let status = Command::new("sh").arg(script).current_dir(root).env("FULL", full).status().expect("sh");
    assert!(status.success());
}

#[test]
fn the_shards_merge_and_a_diff_run_keeps_only_the_equivalent_entries_it_can_match() {
    if !available("sh") || !available("jq") {
        return;
    }
    let root = std::env::temp_dir().join(format!("ward-merge-mutants-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    shard(&root, 0, &[("a", "a.rs:1:1: x", "CaughtMutant"), ("a", "a.rs:2:1: y", "MissedMutant")]);
    shard(&root, 1, &[("b", "b.rs:1:1: z", "Timeout")]);
    let list = "a.rs:2:1: y -- no test can see it\nelsewhere.rs:9:9: q -- not in this run\nb.rs:1:1: z\n";
    fs::write(root.join("mutants-equivalent.txt"), list).expect("list");

    merge(&root, "false");
    let merged: serde_json::Value = serde_json::from_str(&fs::read_to_string(root.join("mutants.out/outcomes.json")).expect("merged")).expect("json");
    assert_eq!(merged["outcomes"].as_array().map(Vec::len), Some(3));
    let kept = fs::read_to_string(root.join("mutants-equivalent.txt")).expect("kept");
    assert_eq!(kept, "a.rs:2:1: y -- no test can see it\nb.rs:1:1: z\n", "the entry of another line goes, the one without a reason stays to be reported");

    fs::write(root.join("mutants-equivalent.txt"), list).expect("list");
    merge(&root, "true");
    assert_eq!(fs::read_to_string(root.join("mutants-equivalent.txt")).expect("full"), list, "a full run keeps every entry");

    shard(&root, 9, &[("w", "w.rs:1:1: v", "CaughtMutant")]);
    let weighted = root.join("mutants-shard-9/outcomes.json");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/scripts/merge-mutants.sh");
    let status = Command::new("sh").arg(script).current_dir(&root).env("MUTANTS_OUTCOMES", &weighted).status().expect("sh");
    assert!(status.success());
    let merged: serde_json::Value = serde_json::from_str(&fs::read_to_string(root.join("mutants.out/outcomes.json")).expect("merged")).expect("json");
    assert_eq!(merged["outcomes"].as_array().map(Vec::len), Some(1), "only the named file is read");
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
}
