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
        let (findings, stages, _) = self.logged();
        (findings, stages)
    }

    /// [`Self::check`], and the `summarized` and `cached` counts of the symbols stage's per-file
    /// summaries, none when the stage was read whole from the cache.
    fn logged(&self) -> (Vec<String>, Vec<String>, Option<(usize, usize)>) {
        let out = Command::new(env!("CARGO_BIN_EXE_ward")).args(["--verbose", "check", "--format", "json", "--max-findings", "0"]).current_dir(&self.0).env_remove("WARD_JOBS").output().expect("run ward");
        let stdout = String::from_utf8(out.stdout).expect("utf-8");
        let stderr = String::from_utf8(out.stderr).expect("utf-8");
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("JSON: {stdout}\n{stderr}"));
        let findings = report["checks"][0]["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}")).iter().map(ToString::to_string).collect();
        let stages = stderr.lines().filter_map(|line| line.split("event=project-stage-cache ").nth(1)).map(str::to_owned).collect();
        let count = |line: &str, key: &str| line.split(key).nth(1)?.split_whitespace().next()?.parse::<usize>().ok();
        let summaries = stderr.lines().find(|line| line.contains("event=symbols-summary-cache")).and_then(|line| Some((count(line, "summarized=")?, count(line, "cached=")?)));
        (findings, stages, summaries)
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

/// Every stage ran and every one gave `outcome`.
fn all(stages: &[String], outcome: &str) -> bool {
    !stages.is_empty() && outcomes(stages).iter().all(|found| *found == outcome)
}

#[test]
fn an_unchanged_project_reads_every_project_wide_stage_from_the_cache_with_the_cold_findings() {
    let project = Project::new();
    let (first, stages) = project.check();
    assert!(all(&stages, "miss"), "{stages:?}");
    assert!(first.iter().any(|finding| finding.contains("ward:architecture/cycles")), "the cycle is found: {first:?}");
    let (second, stages) = project.check();
    assert!(all(&stages, "hit"), "{stages:?}");
    assert_eq!(second, first, "the cached run prints the findings of the cold run");
    assert_eq!(project.cold().check().0, second);
}

#[test]
fn an_edited_file_runs_the_project_wide_stages_again_and_matches_a_cold_run() {
    let project = Project::new();
    project.check();
    project.write("src/app/two/B.java", "package app.two;\npublic class B { public int two() { return 2; } }\n");
    let (edited, stages) = project.check();
    assert!(all(&stages, "miss"), "{stages:?}");
    assert!(!edited.iter().any(|finding| finding.contains("ward:architecture/cycles")), "the cycle is gone: {edited:?}");
    assert_eq!(project.cold().check().0, edited);
    let (again, stages) = project.check();
    assert!(all(&stages, "hit"), "{stages:?}");
    assert_eq!(again, edited);
}

#[test]
fn a_changed_rule_selection_runs_the_project_wide_stages_again() {
    let project = Project::new();
    project.check();
    project.write("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"java.final-parameters\", \"java.final-class\"]\n");
    let (_, stages) = project.check();
    assert!(stages.iter().any(|stage| stage.contains("stage=project:{Java}") && stage.ends_with("outcome=miss")), "the Java project rules run again: {stages:?}");
}

/// #992: a TypeScript config that extends a differently named file is part of what the stages read.
#[test]
fn an_edit_to_the_file_a_tsconfig_extends_runs_the_stages_again() {
    let project = Project::new();
    project.write("web/src/a.ts", "import { b } from \"@lib/b\";\nexport const a = b;\n");
    project.write("web/src/lib/b.ts", "export const b = 1;\n");
    project.write("web/tsconfig.json", "{ \"extends\": \"./shared-options.json\" }\n");
    project.write("web/shared-options.json", "{ \"compilerOptions\": { \"baseUrl\": \"src\", \"paths\": { \"@lib/*\": [\"lib/*\"] } } }\n");
    project.check();
    let (_, stages) = project.check();
    assert!(all(&stages, "hit"), "{stages:?}");
    project.write("web/shared-options.json", "{ \"compilerOptions\": { \"baseUrl\": \"src\", \"paths\": { \"@lib/*\": [\"other/*\"] } } }\n");
    let (edited, stages) = project.check();
    assert!(outcomes(&stages).contains(&"miss"), "an edit to the extended file misses the cache: {stages:?}");
    assert_eq!(project.cold().check().0, edited);
}

#[test]
fn an_edit_to_a_typescript_file_leaves_the_java_stages_cached() {
    let project = Project::new();
    project.write("web/src/a.ts", "export const a = 1;\n");
    project.check();
    project.write("web/src/a.ts", "export const a = 2;\n");
    let (_, stages) = project.check();
    let java: Vec<&String> = stages.iter().filter(|stage| stage.contains(":{Java}")).collect();
    assert!(!java.is_empty() && java.iter().all(|stage| stage.ends_with("outcome=hit")), "{stages:?}");
}

/// #992: the unused-definition rules read every language's files, as a run without the cache does,
/// so an edit to a file of another language runs them again and the findings equal a cold run's.
#[test]
fn an_edit_to_another_language_runs_the_unused_definition_rules_again_with_the_cold_findings() {
    let project = Project::new();
    project.write("tools/a.py", "def used_nowhere():\n    return 1\n");
    project.write("web/b.js", "export const b = 1;\n");
    project.write("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"python.unused-function\"]\n");
    let (first, _) = project.check();
    assert!(first.iter().any(|finding| finding.contains("used_nowhere")), "{first:?}");
    assert!(all(&project.check().1, "hit"));
    project.write("web/b.js", "used_nowhere();\n");
    let (edited, stages) = project.check();
    assert!(stages.iter().any(|stage| stage.contains("stage=symbols") && stage.ends_with("outcome=miss")), "{stages:?}");
    assert_eq!(project.cold().check().0, edited, "the cached run equals the cold run");
}

/// #992: a project in Java, TypeScript and Python with an import cycle in two of them, an
/// architecture violation (a layer that must not depend on another) and unused definitions.
fn mixed() -> Project {
    let project = Project::new();
    project.write("src/cyc_a.py", "import peer_b\n\n\ndef used_nowhere():\n    return peer_b.value\n");
    project.write("src/peer_b.py", "import cyc_a\n\nvalue = cyc_a\n");
    project.write("web/src/domain/d.ts", "import { i } from \"../infrastructure/i\";\nexport const d = i;\n");
    project.write("web/src/infrastructure/i.ts", "export const i = 1;\n");
    project.write("src/app/domain/Domain.java", "package app.domain;\nimport app.infrastructure.Db;\npublic class Domain { public Db db; }\n");
    project.write("src/app/infrastructure/Db.java", "package app.infrastructure;\npublic class Db { }\n");
    project.write("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"python.unused-function\", \"python.cyclic-import\"]\n");
    let toml = std::fs::read_to_string(project.0.join("ward.toml")).expect("read");
    project.write("ward.toml", &format!("{toml}\n[[checks.ward.layers]]\nfrom = [\"domain\"]\nforbidden = [\"infrastructure\"]\n"));
    project
}

/// The summaries cost nothing to a project that did not change, an edit summarizes only the edited
/// file, and the findings of every run equal a cold run's, in text.
#[test]
fn an_edit_summarizes_only_the_edited_file_and_every_run_equals_a_cold_run() {
    let project = mixed();
    let (cold, _, first) = project.logged();
    let files = 9;
    assert_eq!(first, Some((files, 0)), "a first run summarizes every file");
    for rule in ["ward:python/unused-function", "ward:python/cyclic-import", "ward:architecture/layers", "ward:architecture/cycles"] {
        assert!(cold.iter().any(|finding| finding.contains(rule)), "{rule} in {cold:?}");
    }
    let (warm, stages, summaries) = project.logged();
    assert!(all(&stages, "hit"), "{stages:?}");
    assert_eq!(summaries, None, "an unchanged project does no per-file symbols work");
    assert_eq!(warm, cold);
    project.write("src/peer_b.py", "value = 1\n");
    let (edited, _, summaries) = project.logged();
    assert_eq!(summaries, Some((1, files - 1)), "only the edited file is summarized");
    assert!(!edited.iter().any(|finding| finding.contains("ward:python/cyclic-import")), "{edited:?}");
    assert_eq!(project.cold().check().0, edited, "edited equals cold");
    project.write("web/src/infrastructure/i.ts", "export const i = 2;\n");
    let (again, _, summaries) = project.logged();
    assert_eq!(summaries, Some((1, files - 1)));
    assert_eq!(again, project.cold().check().0);
}

/// A Python project with two modules that import each other, beside a Java `src/` directory.
fn python_beside_java(folder: &str) -> Project {
    let project = Project::new();
    let import = if folder.is_empty() { "import" } else { "from pkg import" };
    let at = |name: &str| if folder.is_empty() { name.to_owned() } else { format!("{folder}/{name}") };
    if !folder.is_empty() {
        project.write(&at("__init__.py"), "");
    }
    project.write(&at("cyc_a.py"), &format!("{import} peer_b\n\n\ndef used_nowhere():\n    return peer_b.value\n"));
    project.write(&at("peer_b.py"), &format!("{import} cyc_a\n\nvalue = cyc_a\n"));
    project.write("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"python.unused-function\", \"python.cyclic-import\"]\n");
    project
}

/// The Java `src/` directory is not the source root of Python modules at the project root or in
/// their own folder: the cycle and the unused function are found as they are without Java.
#[test]
fn a_java_src_directory_does_not_hide_the_python_findings() {
    for folder in ["", "pkg"] {
        let project = python_beside_java(folder);
        let (found, _) = project.check();
        for rule in ["ward:python/cyclic-import", "ward:python/unused-function"] {
            assert!(found.iter().any(|finding| finding.contains(rule)), "{rule} with python in {folder:?}: {found:?}");
        }
    }
}
