//! Scenarios of #1056 for `ward doctor`, run through the real binary; the lines are those 0.12.4
//! prints for the same projects. Lines that depend on the machine (executables, JDK) are not asserted.
#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Repository(PathBuf);

impl Repository {
    fn new() -> Repository {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-doctor-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        fs::create_dir_all(&dir).expect("create");
        let repository = Repository(fs::canonicalize(dir).expect("temp dir"));
        assert!(repository.run("git", &["init", "-q"]).status.success());
        repository
    }

    fn run(&self, program: &str, args: &[&str]) -> Output {
        ward_native_gates::infrastructure::process::isolate_git(Command::new(program).args(args).current_dir(&self.0)).output().expect("run")
    }

    fn doctor(&self) -> (String, Option<i32>) {
        // The release lookup needs the network; opted out, the ward line is the same on every runner.
        let mut command = Command::new(env!("CARGO_BIN_EXE_ward"));
        command.arg("doctor").current_dir(&self.0).env("WARD_NO_UPDATE_CHECK", "1");
        let out = ward_native_gates::infrastructure::process::isolate_git(&mut command).output().expect("run");
        (String::from_utf8(out.stdout).expect("utf-8"), out.status.code())
    }

    fn write(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), text).expect("write");
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

#[test]
fn a_directory_without_a_project_fails() {
    let repository = Repository::new();
    let (text, code) = repository.doctor();
    assert_eq!(code, Some(2));
    assert!(text.starts_with("[ERROR] project       No supported project detected.\n[OK] ward          "), "{text}");
}

#[test]
fn an_unconfigured_project_asks_for_init() {
    let repository = Repository::new();
    repository.write("pyproject.toml", "[project]\nname = \"x\"\n");
    let (text, code) = repository.doctor();
    assert_eq!(code, Some(2));
    // Windows canonical paths carry the `\\?\` prefix that the binary does not print.
    let root = repository.0.display().to_string();
    let root = root.trim_start_matches(r"\\?\");
    assert!(text.replace(r"\\?\", "").starts_with(&format!("[OK] project       {root}\n")), "{text}");
    for line in ["[WARNING] venv          No .venv in the project root; create one with 'python3 -m venv .venv'.\n", "[ERROR] configuration Run 'ward init'.\n", "[WARNING] integration   No supported agent integration configured.\n"] {
        assert!(text.contains(line), "{line} in {text}");
    }
}

#[test]
fn a_configured_project_reports_its_integrations_hooks_checks_and_rules() {
    let repository = Repository::new();
    repository.write("pyproject.toml", "[project]\nname = \"x\"\n");
    repository.write("ward.toml", "version = 2\n\n[checks.secrets]\nuses = \"secrets\"\n\n[checks.ward]\nuses = \"ward\"\n\n[checks.lint]\ncommand = [\"ruff\", \"check\"]\n");
    repository.write("ward-rules.toml", "version = 1\n\n[select]\npreset = \"bogus\"\n");
    assert!(repository.run(env!("CARGO_BIN_EXE_ward"), &["integrate", "claude-code"]).status.success());
    assert!(repository.run(env!("CARGO_BIN_EXE_ward"), &["integrate", "codex"]).status.success());
    fs::remove_file(repository.0.join(".codex/hooks.json")).expect("partial");
    assert!(repository.run("git", &["config", "core.hooksPath", ".nohooks"]).status.success());
    let (text, code) = repository.doctor();
    assert_eq!(code, Some(2));
    for line in [
        "[OK] configuration Configuration is present.\n",
        "[WARNING] integration   Configured integrations: claude-code=installed [[FEEDBACK, POST_EDIT, TURN_END]], codex=partial [[FEEDBACK, POST_EDIT, TURN_END]]; re-run integrate to repair.\n",
        "[WARNING] git-hooks     Git runs no hook: core.hooksPath points to '.nohooks', which does not exist. Create the folder, or run 'ward init --shared-hooks' to write the hooks there.\n",
        "[OK] check secrets type secrets\n[OK] check ward    type ward\n[OK] check lint    type command (not a recognized tool; set uses to attach a built-in type)\n",
        "[ERROR] rule configuration ward-rules.toml: [select] preset: expected one of [none, standard, strict, agent], got \"bogus\"\n",
    ] {
        assert!(text.contains(line), "{line} in {text}");
    }
}

#[test]
fn an_unreadable_configuration_is_an_error() {
    let repository = Repository::new();
    repository.write("pyproject.toml", "[project]\nname = \"x\"\n");
    repository.write("ward.toml", "version = 2\n[checks\n");
    let (text, _) = repository.doctor();
    assert!(text.contains("[ERROR] configuration Configuration could not be read. Fix ward.toml and run doctor again.\n"), "{text}");
}
