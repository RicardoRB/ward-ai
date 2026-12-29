//! A repository exported by the hook of another repository (`GIT_DIR` of a linked worktree's
//! `pre-push`) must not reach the `git` that Ward and its test setups start.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use ward_native_gates::domain::process::CommandRunner;
use ward_native_gates::infrastructure::process::{git_command, isolate_git, ProcessRunner};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ward-git-env-{name}-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    fs::create_dir_all(&dir).expect("folder");
    fs::canonicalize(dir).expect("canonical")
}

fn hook_repository(name: &str) -> PathBuf {
    let hook = scratch(name);
    assert!(git_command().args(["init", "-q"]).current_dir(&hook).status().expect("git").success());
    hook
}

fn snapshot(hook: &Path) -> (String, Vec<String>) {
    let mut entries: Vec<String> = fs::read_dir(hook.join(".git")).expect("gitdir").map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned()).collect();
    entries.sort();
    (fs::read_to_string(hook.join(".git/config")).expect("config"), entries)
}

#[test]
fn git_of_the_project_folder_wins_over_the_repository_variables() {
    let (hook, project) = (hook_repository("wins-hook"), hook_repository("wins-project"));
    let mut command = Command::new("git");
    command.args(["rev-parse", "--absolute-git-dir"]).current_dir(&project).env("GIT_DIR", hook.join(".git"));
    let top = isolate_git(&mut command).output().expect("git");
    let found = fs::canonicalize(String::from_utf8_lossy(&top.stdout).trim()).expect("git dir");
    assert_eq!(found, fs::canonicalize(project.join(".git")).expect("project git dir"));
}

#[test]
fn other_programs_keep_the_repository_variables() {
    let mut command = Command::new("sh");
    command.args(["-c", "printf %s \"$GIT_DIR\""]).env("GIT_DIR", "kept");
    assert_eq!(isolate_git(&mut command).output().expect("sh").stdout, b"kept");
}

/// Runs the setup below in a child test process that inherits `GIT_DIR` of the hook repository.
#[test]
fn a_hook_repository_is_left_unchanged_by_the_git_setups() {
    let hook = hook_repository("child-hook");
    let before = snapshot(&hook);
    let status = Command::new(std::env::current_exe().expect("test binary"))
        .args(["--ignored", "--exact", "the_setup_started_under_a_hook_environment"])
        .env("GIT_DIR", hook.join(".git"))
        .status()
        .expect("child");
    assert!(status.success(), "the setup failed under GIT_DIR");
    assert_eq!(snapshot(&hook), before, "the hook repository changed");
}

#[test]
#[ignore = "runs only as the child of a_hook_repository_is_left_unchanged_by_the_git_setups"]
fn the_setup_started_under_a_hook_environment() {
    assert!(std::env::var_os("GIT_DIR").is_some(), "run through the parent test");
    let project = scratch("child-project");
    let runner = |arguments: &[&str]| ProcessRunner.run(&arguments.iter().map(|part| (*part).to_owned()).collect::<Vec<_>>(), &project, Duration::from_secs(60));
    assert_eq!(runner(&["git", "init", "-q"]).exit_code, 0);
    fs::write(project.join("a.txt"), "a\n").expect("file");
    assert_eq!(runner(&["git", "add", "."]).exit_code, 0);
    assert_eq!(runner(&["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-qm", "one"]).exit_code, 0);
    assert!(git_command().args(["rev-parse", "HEAD"]).current_dir(&project).status().expect("git").success());
    assert!(project.join(".git/index").is_file(), "the project got its own repository");
}
