//! #992: the project-wide stages of the `ward` gate (project rules, unused definitions and cycles,
//! duplicate code) are read from the cache when nothing they read changed, and an edit runs them
//! again with the findings a cold run gives.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const FILES: [(&str, &str); 4] = [
    ("src/app/one/A.java", "package app.one;\nimport app.two.B;\npublic class A { public B b; }\n"),
    ("src/app/two/B.java", "package app.two;\nimport app.one.A;\npublic class B { public A a; }\n"),
    ("src/app/one/C.java", "package app.one;\npublic class C { public int one() { return 1; } }\n"),
    ("ward.toml", "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.cycles]\nroots = [\"src/app\"]\n"),
];

struct Project(PathBuf);

impl Project {
    fn new() -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-stage-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        let project = Project(dir);
        for (path, text) in FILES {
            project.write(path, text);
        }
        project.write("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"java.final-parameters\"]\n");
        project
    }

    fn write(&self, path: &str, text: &str) {
        let target = self.0.join(path);
        fs::create_dir_all(target.parent().expect("parent")).expect("create");
        fs::write(target, text).expect("write");
    }

    /// The findings of `ward check` and the outcome (`hit` or `miss`) of each project-wide stage.
    fn check(&self) -> (Vec<String>, Vec<String>) {
        let out = Command::new(env!("CARGO_BIN_EXE_ward")).args(["--verbose", "check", "--format", "json", "--max-findings", "0"]).current_dir(&self.0).env_remove("WARD_JOBS").output().expect("run ward");
        let stdout = String::from_utf8(out.stdout).expect("utf-8");
        let stderr = String::from_utf8(out.stderr).expect("utf-8");
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("JSON: {stdout}\n{stderr}"));
        let findings = report["checks"][0]["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}")).iter().map(ToString::to_string).collect();
        let stages = stderr.lines().filter_map(|line| line.split("event=project-stage-cache ").nth(1)).map(str::to_owned).collect();
        (findings, stages)
    }

    fn cold(&self) -> Project {
        let copy = Project(self.0.with_file_name(format!("{}-cold", self.0.file_name().expect("name").to_string_lossy())));
        copy_tree(&self.0, &copy.0);
        copy
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create");
    for entry in fs::read_dir(from).expect("read") {
        let entry = entry.expect("entry");
        if entry.file_name() == ".ward" {
            continue;
        }
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn outcomes(stages: &[String]) -> Vec<&str> {
    stages.iter().map(|stage| stage.rsplit("outcome=").next().expect("outcome")).collect()
}

#[test]
fn an_unchanged_project_reads_every_project_wide_stage_from_the_cache_with_the_cold_findings() {
    let project = Project::new();
    let (first, stages) = project.check();
    assert_eq!(outcomes(&stages), ["miss", "miss", "miss"], "{stages:?}");
    assert!(first.iter().any(|finding| finding.contains("ward:architecture/cycles")), "the cycle is found: {first:?}");
    let (second, stages) = project.check();
    assert_eq!(outcomes(&stages), ["hit", "hit", "hit"], "{stages:?}");
    assert_eq!(second, first, "the cached run prints the findings of the cold run");
    assert_eq!(project.cold().check().0, second);
}

#[test]
fn an_edited_file_runs_the_project_wide_stages_again_and_matches_a_cold_run() {
    let project = Project::new();
    project.check();
    project.write("src/app/two/B.java", "package app.two;\npublic class B { public int two() { return 2; } }\n");
    let (edited, stages) = project.check();
    assert_eq!(outcomes(&stages), ["miss", "miss", "miss"], "{stages:?}");
    assert!(!edited.iter().any(|finding| finding.contains("ward:architecture/cycles")), "the cycle is gone: {edited:?}");
    assert_eq!(project.cold().check().0, edited);
    let (again, stages) = project.check();
    assert_eq!(outcomes(&stages), ["hit", "hit", "hit"], "{stages:?}");
    assert_eq!(again, edited);
}

#[test]
fn a_changed_rule_selection_runs_the_project_wide_stages_again() {
    let project = Project::new();
    project.check();
    project.write("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"java.final-parameters\", \"java.final-class\"]\n");
    let (_, stages) = project.check();
    assert!(outcomes(&stages).iter().all(|outcome| *outcome == "miss"), "{stages:?}");
}
