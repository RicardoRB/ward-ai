//! #992: the project-wide stages of the `ward` gate (project rules, unused definitions and cycles,
//! duplicate code) are read from the cache when nothing they read changed, and an edit runs them
//! again with the findings a cold run gives.
#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "support/copy_tree.rs"]
mod copy_tree;
#[path = "support/ward_run.rs"]
mod ward_run;
use copy_tree::copy_tree;
use ward_run::{parse_report, run_check};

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
        let (stdout, stderr) = run_check(&self.0, &["--verbose"]);
        let report = parse_report(&stdout, &stderr);
        let findings = report["checks"][0]["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}")).iter().map(ToString::to_string).collect();
        let stages = stderr.lines().filter_map(|line| line.split("event=project-stage-cache ").nth(1)).map(without_time).collect();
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
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

/// An event line without the time it ends with.
fn without_time(line: &str) -> String {
    line.split(" at_ms=").next().unwrap_or_default().to_owned()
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

/// A method of enough tokens to be a copy, named `name`, in Swift and in Java.
fn swift_method(name: &str) -> String {
    format!("func {name}(values: [Int]) -> Int {{\n    var total = 0\n    for value in values {{\n        if value > 10 {{ total += value * 2 }} else {{ total -= value }}\n    }}\n    return total\n}}\n")
}

fn java_class(name: &str) -> String {
    format!("public class {name} {{\n    int sum(int[] values) {{\n        int total = 0;\n        for (int value : values) {{\n            if (value > 10) {{ total += value * 2; }} else {{ total -= value; }}\n        }}\n        return total;\n    }}\n}}\n")
}

/// The options of the duplicate-code rules of both languages, with `extra` lines for Java's.
fn duplicate_rules(extra: &str) -> String {
    format!("version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"swift.duplicate-code\", \"java.duplicate-code\"]\n\n[rules.swift.duplicate-code]\nmin-tokens = 20\n\n[rules.java.duplicate-code]\nmin-tokens = 20\n{extra}")
}

impl Project {
    /// The findings of `ward check`, and for each language of the project whose duplicate-code
    /// stage ran, `<language> parsed=<n> cached=<n>`.
    fn duplicates(&self) -> (Vec<String>, Vec<String>) {
        let (stdout, stderr) = run_check(&self.0, &["--verbose"]);
        let report = parse_report(&stdout, &stderr);
        let findings = report["checks"][0]["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}")).iter().map(ToString::to_string).collect();
        let work = stderr
            .lines()
            .filter_map(|line| line.split("event=duplicate-code rule=ward:").nth(1))
            .map(without_time)
            .filter(|line| !line.contains(" files=0 "))
            .map(|line| {
                let language = line.split('/').next().expect("language");
                let counts = line.split_once(" parsed=").expect("counts").1;
                format!("{language} parsed={counts}")
            })
            .collect();
        (findings, work)
    }

    /// [`Self::duplicates`] after writing `text`, checked against a run without a cache.
    fn duplicates_after(&self, path: &str, text: &str) -> (Vec<String>, Vec<String>) {
        self.write(path, text);
        let (warm, work) = self.duplicates();
        let cold = self.cold();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(cold.0.join(".ward")));
        assert_eq!(cold.duplicates().0, warm, "the run that reads stored tokens equals a cold run after {path}");
        (warm, work)
    }
}

/// #1361: the tokens of each file are kept, so an edit parses only the edited file for the
/// duplicate-code rules, and the findings are those of a cold run.
#[test]
fn an_edit_parses_only_the_edited_file_for_duplicate_code_and_every_run_equals_a_cold_run() {
    let project = Project::new();
    project.write("swift/One.swift", &swift_method("one"));
    project.write("swift/Two.swift", &swift_method("two"));
    project.write("swift/Three.swift", "let three = 3\n");
    project.write("src/app/dup/First.java", &java_class("First"));
    project.write("src/app/dup/Second.java", &java_class("Second"));
    project.write("ward-rules.toml", &duplicate_rules(""));
    let (first, work) = project.duplicates();
    let copies = |findings: &[String], language: &str| findings.iter().filter(|finding| finding.contains(&format!("ward:{language}/duplicate-code"))).count();
    assert_eq!((copies(&first, "swift"), copies(&first, "java")), (1, 1), "{first:?}");
    assert_eq!(work, ["java parsed=5 cached=0", "swift parsed=3 cached=0"]);

    let (commented, work) = project.duplicates_after("swift/Three.swift", "let three = 3\n// a comment\n");
    assert_eq!(work, ["swift parsed=1 cached=2"]);
    assert_eq!(commented, first);

    let (changed, work) = project.duplicates_after("swift/Two.swift", &swift_method("two").replace("value > 10", "value < 10").replace("total -= value", "total = 0"));
    assert_eq!(work, ["swift parsed=1 cached=2"]);
    assert_ne!(changed, first, "the changed copy is shorter");

    let (added, work) = project.duplicates_after("swift/Three.swift", &swift_method("three"));
    assert_eq!(work, ["swift parsed=1 cached=2"]);
    assert_eq!(copies(&added, "swift"), 1, "{added:?}");

    let (_, work) = project.duplicates_after("src/app/dup/Second.java", &java_class("Renamed"));
    assert_eq!(work, ["java parsed=1 cached=4"]);

    project.write("swift/Two.swift", &swift_method("two"));
    project.write("swift/Three.swift", "let three = 3\n");
    let (undone, _) = project.duplicates_after("src/app/dup/Second.java", &java_class("Second"));
    assert_eq!(undone, first);

    let (ignored, work) = project.duplicates_after("ward-rules.toml", &duplicate_rules("ignore-identifiers = true\n"));
    assert_eq!(work, ["java parsed=5 cached=0"], "an ignore option changes the tokens");
    assert_eq!(copies(&ignored, "swift"), 1, "{ignored:?}");
}

/// #1414: the text that a test tool writes into an inline snapshot is stored as a gap, which equals
/// no token, not even the gap of the same text in another file.
#[test]
fn stored_snapshot_gaps_equal_no_token_in_a_warm_run() {
    let project = Project::new();
    let written = "export const page = `the home page lists one item and then two more items`;\n";
    let snapshot = |name: &str| format!("expect({name}).toMatchInlineSnapshot(`the home page lists one item and then two more items`);\n");
    project.write("src/one.test.ts", &snapshot("one"));
    project.write("src/two.test.ts", &snapshot("two"));
    project.write("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"typescript.duplicate-code\"]\n\n[rules.typescript.duplicate-code]\nmin-tokens = 9\n");
    let copies = |findings: Vec<String>| findings.into_iter().filter(|finding| finding.contains("duplicate-code")).collect::<Vec<_>>();
    let (first, work) = project.duplicates();
    assert_eq!(copies(first), Vec::<String>::new());
    assert_eq!(work, ["typescript parsed=2 cached=0"]);

    let (warm, work) = project.duplicates_after("src/three.ts", written);
    assert_eq!(work, ["typescript parsed=1 cached=2"]);
    assert_eq!(copies(warm), Vec::<String>::new());
}
