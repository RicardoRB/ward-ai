//! With the `ward.toml` that `ward init` writes, which has no `paths` table for the `ward` check:
//! the check after an edit analyses the edited file alone, and the check of a staged edit, as the
//! Git hook runs it, reports what the edit added to the whole project.
use crate::edited_project::Project;
use crate::languages::{CSHARP, RUST};
use crate::project::check_of;
use std::process::Command;

struct Initialised {
    /// The preset of `ward init` that holds the duplicate code rule.
    preset: &'static str,
    /// The project before `ward init`.
    files: &'static [(&'static str, &'static str)],
    /// The staged edit: a new file that adds duplicate code. The toolchains whose init starts no
    /// other tool have no import cycle or unused definition rule; `defaults.rs` covers those.
    staged: &'static [(&'static str, &'static str)],
    reported: &'static [&'static str],
}

const CSHARP_PROJECT: Initialised = Initialised {
    preset: "standard",
    files: &[CSHARP.fixed[0], CSHARP.sink],
    staged: &[CSHARP.other],
    reported: &["ward:csharp/duplicate-code"],
};

const RUST_PROJECT: Initialised = Initialised {
    preset: "strict",
    files: &[RUST.fixed[0], RUST.caller, RUST.sink],
    staged: &[RUST.other],
    reported: &["ward:rust/duplicate-code"],
};

const TABLE: &str = "\n[checks.ward.paths]\nmatch = [\"**\"]\n";

fn initialised(toolchain: &Initialised, table: &str) -> Project {
    let project = Project::new(toolchain.files);
    let out = Command::new(env!("CARGO_BIN_EXE_ward")).args(["init", "--preset", toolchain.preset, "--yes"]).current_dir(&project.0).env("WARD_NO_UPDATE_CHECK", "1").output().expect("run ward init");
    assert!(out.status.success(), "ward init failed: {}", String::from_utf8_lossy(&out.stderr));
    let written = std::fs::read_to_string(project.0.join("ward.toml")).expect("ward.toml");
    assert!(!written.contains("[checks.ward.paths]"), "{written}");
    project.write("ward.toml", &format!("{written}{table}"));
    project
}

fn after_an_edit_and_in_the_git_hook(toolchain: &Initialised) {
    let edited = toolchain.files.last().expect("a source file").0;
    for table in ["", TABLE] {
        let project = initialised(toolchain, table);
        let after = check_of(&project, Some("edit"), &[edited], &[]);
        assert!(after.analysed == 1 && after.waiting > 0, "{table:?}: {after:?}");
        for (path, text) in toolchain.staged {
            project.write(path, text);
        }
        let staged: Vec<&str> = toolchain.staged.iter().map(|(path, _)| *path).collect();
        let hook = check_of(&project, Some("pre-commit"), &staged, &[]);
        assert_eq!(hook.waiting, 0, "{table:?}: {hook:?}");
        for rule in toolchain.reported {
            assert!(hook.rules().contains(rule), "{table:?} {rule}: {hook:?}");
        }
    }
}

#[test]
fn an_initialised_csharp_project_checks_edits_alone_and_staged_files_against_the_project() {
    after_an_edit_and_in_the_git_hook(&CSHARP_PROJECT);
}

#[test]
fn an_initialised_rust_project_checks_edits_alone_and_staged_files_against_the_project() {
    after_an_edit_and_in_the_git_hook(&RUST_PROJECT);
}
