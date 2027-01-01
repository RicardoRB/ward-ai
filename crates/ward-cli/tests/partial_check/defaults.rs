//! What a project gets without a `[checks.ward.paths]` table, as `ward init` writes it: the check
//! after an edit reads the edited files alone, and a Git hook, which runs another profile, reads
//! everything, with a table and without one.
use crate::edited_project::Project;
use crate::languages::PYTHON;
use crate::project::{check_of, Run};

const RULES: &str = "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"python.duplicate-code\", \"python.cyclic-import\", \"python.unused-function\", \"python.path-injection\"]\n";

const TABLE: &str = "\n[checks.ward.paths]\nmatch = [\"**/*.py\"]\n";

const OPENS_THE_REQUEST: &str = "from flask import request\n\n\ndef read():\n    with open(request.args.get(\"file\")) as handle:\n        return handle.read()\n";

/// A project with a finding of each rule: an injection in `web.py` and `page.py`, an unused
/// function in `files.py`, the block of `files.py` again in `other.py`, and an import cycle.
fn started(table: &str) -> Project {
    let files = [
        PYTHON.sink,
        PYTHON.other,
        ("web.py", OPENS_THE_REQUEST),
        ("page.py", OPENS_THE_REQUEST),
        ("first.py", "import second\n\n\ndef one():\n    return second.two()\n"),
        ("second.py", "import first\n\n\ndef two():\n    return first.one()\n"),
    ];
    let project = Project::new(&files);
    project.write("ward.toml", &format!("version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\", \"edit\", \"pre-commit\"]\n{table}"));
    project.write("ward-rules.toml", RULES);
    project
}

fn files_of(run: &Run) -> Vec<&str> {
    run.findings.iter().filter_map(|finding| finding["file"].as_str()).collect()
}

#[test]
fn without_a_paths_table_the_check_after_an_edit_analyses_only_the_edited_file() {
    let project = started("");
    for profile in [Some("edit"), None] {
        let after = check_of(&project.cold(), profile, &["web.py"], &[]);
        assert_eq!(after.analysed, 1, "{after:?}");
        assert_eq!(files_of(&after), ["web.py"], "{after:?}");
        assert!(after.waiting > 0 && after.summary.contains("project rule(s) wait for the full check"), "{after:?}");
    }
}

const EVERY_RULE: [&str; 4] = ["ward:python/duplicate-code", "ward:python/cyclic-import", "ward:python/unused-function", "ward:python/path-injection"];

/// A run of another profile with paths, as a Git hook makes it.
fn hook_and_full(table: &str, paths: &[&str]) -> (Run, Run) {
    let project = started(table);
    let hook = check_of(&project, Some("pre-commit"), paths, &[]);
    assert_eq!(hook.waiting, 0, "{table:?}: nothing waits");
    assert!(hook.analysed > paths.len() as u64, "{table:?}: the whole project is analysed: {hook:?}");
    for rule in EVERY_RULE {
        assert!(hook.rules().contains(rule), "{table:?} {rule}: {hook:?}");
    }
    let full = check_of(&project.cold(), None, &[], &[]);
    (hook, full)
}

#[test]
fn a_git_hook_without_a_paths_table_reports_every_finding_of_the_project() {
    let (hook, full) = hook_and_full("", &["web.py"]);
    assert_eq!(hook.findings, full.findings);
}

#[test]
fn a_git_hook_with_a_paths_table_reports_the_project_rules_of_the_changed_files() {
    let changed = ["files.py", "first.py", "web.py"];
    let (hook, full) = hook_and_full(TABLE, &changed);
    let of_the_changed: Vec<_> = full.findings.iter().filter(|finding| changed.iter().any(|path| finding["file"] == *path)).cloned().collect();
    assert_eq!(hook.findings, of_the_changed);
    assert!(!files_of(&hook).contains(&"page.py"), "{hook:?}");
}

#[test]
fn an_edit_of_the_rule_file_runs_the_check_after_it_in_full() {
    let project = started("");
    let after = check_of(&project, Some("edit"), &["ward-rules.toml"], &[]);
    assert!(after.waiting == 0 && after.rules().contains("ward:python/cyclic-import"), "{after:?}");
}

#[test]
fn an_edit_of_a_file_that_no_rule_reads_passes_without_reading_the_project() {
    for table in ["", "\n[checks.ward.paths]\nmatch = [\"**\"]\n"] {
        let project = started(table);
        project.write("README.md", "# Shop\n");
        let after = check_of(&project, Some("edit"), &["README.md"], &[]);
        assert!(after.analysed == 0 && after.waiting == 0 && after.findings.is_empty(), "{table:?}: {after:?}");
        assert!(after.summary.starts_with("No edited file is a source file"), "{after:?}");
        assert!(!project.0.join(".ward").exists(), "{table:?}: nothing was indexed");
    }
}

#[test]
fn an_edit_of_a_build_configuration_file_runs_the_check_after_it_in_full() {
    let project = started("");
    project.write("pyproject.toml", "[project]\nname = \"shop\"\nversion = \"1\"\n");
    let after = check_of(&project, Some("edit"), &["pyproject.toml"], &[]);
    assert!(after.waiting == 0 && after.rules().contains("ward:python/cyclic-import"), "{after:?}");
}

/// An entry that no run wrote is beyond the limit, which only a listing of the entries can see.
#[test]
fn the_check_after_an_edit_leaves_the_cache_unlisted_and_a_full_check_prunes_it() {
    let project = started("");
    let unlisted = ".ward/cache/analysis/unlisted.json";
    let text = std::fs::read_to_string(project.0.join("ward.toml")).expect("ward.toml");
    project.write("ward.toml", &format!("{text}\n[cache]\nmax-size-mib = 1\n"));
    check_of(&project, None, &[], &[]);
    project.write(unlisted, &"x".repeat(2 * 1024 * 1024));
    check_of(&project, Some("edit"), &["web.py"], &[]);
    assert!(project.0.join(unlisted).exists(), "the check after an edit does not list the entries");
    check_of(&project, None, &[], &[]);
    assert!(!project.0.join(unlisted).exists(), "the full check removes what is beyond the limit");
}
