//! Runs a build tool as a child process, as an argument vector and never through a shell.

mod launcher;

pub use launcher::launcher;

use crate::domain::process::{CommandOutput, CommandRunner};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// How long `wait` sleeps between two looks at a running child.
const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// The variables `git rev-parse --local-env-vars` lists. A hook of another repository (a linked
/// worktree's `pre-push`) exports them, and they would send every `git` Ward starts to that repository.
pub const GIT_REPOSITORY_VARIABLES: [&str; 15] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_OBJECT_DIRECTORY",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_COMMON_DIR",
];

/// Removes the repository variables from `command` when it starts `git`: Ward runs git in the
/// project folder, which then decides the repository. Other programs keep their environment.
pub fn isolate_git(command: &mut Command) -> &mut Command {
    let is_git = Path::new(command.get_program()).file_stem().is_some_and(|name| name == "git");
    if is_git {
        for variable in GIT_REPOSITORY_VARIABLES {
            command.env_remove(variable);
        }
    }
    command
}

/// A `git` command that ignores the repository variables of the environment, for test setups.
pub fn git_command() -> Command {
    let mut command = Command::new("git");
    isolate_git(&mut command);
    command
}

#[derive(Default)]
pub struct ProcessRunner;

impl CommandRunner for ProcessRunner {
    fn run(&self, arguments: &[String], directory: &Path, limit: Duration) -> CommandOutput {
        let Some((program, rest)) = arguments.split_first() else { return failure("no command") };
        let mut command = Command::new(launcher(Path::new(program)));
        isolate_git(command.args(rest).current_dir(directory).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()));
        let spawned = command.spawn();
        match spawned {
            Ok(child) => wait(child, limit),
            Err(error) => failure(&error.to_string()),
        }
    }
}

fn failure(message: &str) -> CommandOutput {
    CommandOutput { exit_code: -1, stdout: String::new(), stderr: message.to_owned(), execution_error: Some("PROCESS_START".to_owned()) }
}

fn drain<R: Read + Send + 'static>(stream: Option<R>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut stream) = stream {
            if let Err(error) = stream.read_to_end(&mut bytes) {
                log::debug!("event=process-drain result=read-failed error={error}");
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

fn wait(mut child: std::process::Child, limit: Duration) -> CommandOutput {
    let (stdout, stderr) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() < limit => thread::sleep(POLL_INTERVAL),
            _ => {
                if let Err(error) = child.kill() {
                    log::debug!("event=process-kill result=failed error={error}");
                }
                if let Err(error) = child.wait() {
                    log::debug!("event=process-wait result=failed error={error}");
                }
                break None;
            }
        }
    };
    let (stdout, stderr) = (stdout.join().unwrap_or_default(), stderr.join().unwrap_or_default());
    match status {
        Some(status) => CommandOutput { exit_code: status.code().unwrap_or(-1), stdout, stderr, execution_error: None },
        None => CommandOutput { exit_code: -1, stdout, stderr, execution_error: Some("PROCESS_TIMEOUT".to_owned()) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(arguments: &[&str], limit: Duration) -> CommandOutput {
        let arguments: Vec<String> = arguments.iter().map(|part| (*part).to_owned()).collect();
        ProcessRunner.run(&arguments, Path::new("."), limit)
    }

    #[test]
    fn captures_output_and_exit_code() {
        let output = run(&["sh", "-c", "echo out; echo err >&2; exit 3"], Duration::from_secs(10));
        assert_eq!((output.exit_code, output.stdout.trim(), output.stderr.trim(), output.execution_error), (3, "out", "err", None));
    }

    #[test]
    fn a_missing_program_and_a_timeout_are_execution_errors() {
        assert_eq!(run(&["no-such-program-ward"], Duration::from_secs(1)).execution_error.as_deref(), Some("PROCESS_START"));
        assert_eq!(run(&["sleep", "5"], Duration::from_millis(100)).execution_error.as_deref(), Some("PROCESS_TIMEOUT"));
        assert_eq!(run(&[], Duration::from_secs(1)).execution_error.as_deref(), Some("PROCESS_START"));
    }
}
