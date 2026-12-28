//! A project that is checked after an edit and in full, and the comparison of the two.
use crate::edited_project::{Edit, Project};
use crate::ward_run::parse_report;
use serde_json::Value;
use std::collections::BTreeSet;
use std::process::Command;
use std::sync::OnceLock;
use ward_cli::infrastructure::analysis::{bundled_catalog, bundled_toolkit};

/// What a run of `ward check` reported for the `ward` gate.
#[derive(Debug)]
pub struct Run {
    pub findings: Vec<Value>,
    /// The errors and the rules that could not run.
    pub output: String,
    pub analysed: u64,
    /// The count of `projectRulesNotRun`; 0 when the report has none.
    pub waiting: u64,
    pub summary: String,
    /// What the run logged (`--verbose`).
    pub log: String,
}

impl Run {
    /// The findings in the files of `paths` whose rule does not wait for the full check.
    pub fn after_an_edit_of(&self, paths: &[&str]) -> Vec<Value> {
        let kept = |finding: &&Value| {
            let file = finding["file"].as_str().unwrap_or_default().replace('\\', "/");
            let rule = finding["rule"].as_str().unwrap_or_default();
            paths.contains(&file.as_str()) && !waiting_rules().contains(rule)
        };
        self.findings.iter().filter(kept).cloned().collect()
    }

    pub fn rules(&self) -> BTreeSet<&str> {
        self.findings.iter().filter_map(|finding| finding["rule"].as_str()).collect()
    }
}

/// The ids of the bundled rules that run only over the whole project, as the engine says.
pub fn waiting_rules() -> &'static BTreeSet<String> {
    static WAITING: OnceLock<BTreeSet<String>> = OnceLock::new();
    WAITING.get_or_init(|| bundled_toolkit().engine.waiting_rules(&bundled_catalog().0))
}

/// A project of `files` whose `ward` check reads `glob` with the rules `select` says, `full` being
/// the paths that make a check after an edit a full one.
pub fn project(glob: &str, select: &str, full: &str, files: &[(&str, &str)]) -> Project {
    let project = Project::new(files);
    project.write("ward.toml", &format!("version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\", \"edit\"]\n\n[checks.ward.paths]\nmatch = [\"{glob}\"]\nfull = [{full}]\n"));
    project.write("ward-rules.toml", &format!("version = 1\n\n[select]\n{select}\n"));
    project
}

/// The report of a check after an edit of `paths`, or of a full check when there is none.
pub fn check(project: &Project, paths: &[&str]) -> Run {
    check_of(project, (!paths.is_empty()).then_some("edit"), paths, &[])
}

/// The report of `ward check`, of `profile` and of `paths` as they are given.
pub fn check_of(project: &Project, profile: Option<&str>, paths: &[&str], more: &[&str]) -> Run {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ward"));
    command.args(["--verbose", "check", "--format", "json", "--max-findings", "0"]).args(more);
    profile.iter().for_each(|profile| {
        command.args(["--profile", profile]);
    });
    paths.iter().for_each(|path| {
        command.args(["--path", path]);
    });
    let out = command.current_dir(&project.0).env_remove("WARD_JOBS").env("WARD_NO_UPDATE_CHECK", "1").output().expect("run ward");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let root = project.0.to_str().expect("path");
    let stdout = String::from_utf8_lossy(&out.stdout).replace(root, "<ROOT>");
    let report = parse_report(&stdout, &stderr);
    let gate = report["checks"].as_array().and_then(|checks| checks.iter().find(|check| check["name"] == "ward")).unwrap_or_else(|| panic!("no ward check: {report}"));
    Run {
        findings: gate["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}")).clone(),
        output: gate["output"].as_str().unwrap_or_default().to_owned(),
        analysed: gate["files"]["analysed"].as_u64().unwrap_or_default(),
        waiting: gate["projectRulesNotRun"].as_u64().unwrap_or_default(),
        summary: gate["summary"].as_str().unwrap_or_default().to_owned(),
        log: stderr,
    }
}

/// Applies `edits`, then checks after an edit of `paths` with the cache of the runs before it and
/// without one, then in full, warm and cold: the check after the edit reports what the cold full
/// check reports for those files, apart from the rules that wait, and the warm full check, which
/// takes the edited files from the cache, reports what the cold one reports. Gives the check after
/// the edit and the warm full check.
pub fn step(project: &Project, edits: &[Edit], paths: &[&str], what: &str) -> (Run, Run) {
    edits.iter().for_each(|edit| project.apply(edit));
    let alone = check(&project.cold(), paths);
    let partial = check(project, paths);
    let full = check(project, &[]);
    let cold = check(&project.cold(), &[]);
    assert_eq!(partial.findings, cold.after_an_edit_of(paths), "{what}: the check after the edit and the full check differ");
    assert_eq!(alone.findings, partial.findings, "{what}: with and without a cache the check after the edit differs");
    assert_eq!(partial.output, cold.output, "{what}: the errors differ");
    assert_eq!(full.findings, cold.findings, "{what}: after the check of the edit, warm and cold full checks differ");
    assert_eq!(full.output, cold.output, "{what}: the errors of the warm full check differ");
    (partial, full)
}
