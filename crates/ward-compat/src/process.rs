//! Runs processes for the drivers: Ward, Git and the toolchains.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};

/// Environment variables added to a process; the rest is inherited.
pub type Env = BTreeMap<String, String>;

/// The exit code and the output of one process.
#[derive(Debug, Clone)]
pub struct Run {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    /// Both streams, for a failure message.
    pub fn output(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

/// Runs `program` with `args` in `dir` with `env` added; standard input is empty. `CARGO`, which
/// `cargo test` sets to the workspace's own cargo, is removed: a cargo subcommand such as
/// `cargo llvm-cov` would otherwise build with that cargo instead of the cell's toolchain.
///
/// # Panics
/// When the process cannot start, such as a toolchain that is not installed.
pub fn exec(program: &Path, args: &[&str], dir: &Path, env: &Env) -> Run {
    let mut command = Command::new(program);
    // The hook of a linked worktree exports these; they would send every git of a cell to that repository.
    for variable in ["GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_CONFIG", "GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT", "GIT_OBJECT_DIRECTORY", "GIT_DIR", "GIT_WORK_TREE", "GIT_IMPLICIT_WORK_TREE", "GIT_GRAFT_FILE", "GIT_INDEX_FILE", "GIT_NO_REPLACE_OBJECTS", "GIT_REPLACE_REF_BASE", "GIT_PREFIX", "GIT_SHALLOW_FILE", "GIT_COMMON_DIR"] {
        command.env_remove(variable);
    }
    let output = command
        .args(args)
        .current_dir(dir)
        .env_remove("CARGO")
        .envs(env)
        .stdin(Stdio::null())
        .output()
        .unwrap_or_else(|e| panic!("cannot start {}: {e}", program.display()));
    Run {
        status: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// The `PATH` value that puts `first` before the current one.
pub fn path_with_first(first: &Path) -> String {
    let current = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![first.to_path_buf()];
    paths.extend(std::env::split_paths(&current));
    std::env::join_paths(paths).expect("a joinable PATH").to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_directory_goes_first_on_the_path() {
        let value = path_with_first(Path::new("/opt/jdk/bin"));
        assert!(value.starts_with("/opt/jdk/bin"), "{value}");
    }

    #[cfg(unix)]
    #[test]
    fn exec_reports_the_exit_code_and_both_streams() {
        let run = exec(Path::new("/bin/sh"), &["-c", "echo out; echo err >&2; exit 3"], Path::new("/"), &Env::new());
        assert_eq!((run.status, run.stdout.trim(), run.stderr.trim()), (3, "out", "err"));
    }

    #[cfg(unix)]
    #[test]
    fn exec_does_not_pass_on_the_cargo_of_the_test_run() {
        assert!(std::env::var_os("CARGO").is_some(), "cargo test sets CARGO");
        let run = exec(Path::new("/bin/sh"), &["-c", "echo ${CARGO-unset}"], Path::new("/"), &Env::new());
        assert_eq!(run.stdout.trim(), "unset");
    }
}
