//! The port that runs a command as an argument vector, never through a shell.

use std::path::Path;
use std::time::Duration;

/// The outcome of a finished or failed process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandResult {
    /// The exit code, or -1 when the process could not start.
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub duration: Duration,
    /// Why it could not run, when it did not.
    pub execution_error: Option<String>,
}

/// The execution error of a process that could not start.
pub const START_FAILURE: &str = "PROCESS_START_FAILURE";

impl CommandResult {
    pub fn finished(exit_code: i32, stdout: &str, stderr: &str, duration: Duration) -> CommandResult {
        CommandResult {
            exit_code,
            stdout: stdout.to_owned(),
            stderr: stderr.to_owned(),
            duration,
            execution_error: None,
        }
    }

    pub fn could_not_start(executable: &str, reason: &str, duration: Duration) -> CommandResult {
        CommandResult {
            exit_code: -1,
            stdout: String::new(),
            stderr: format!("Could not start {executable}: {reason}"),
            duration,
            execution_error: Some(START_FAILURE.to_owned()),
        }
    }

    pub fn succeeded(&self) -> bool {
        self.exit_code == 0
    }
}

pub trait CommandExecutor {
    fn execute(&self, command: &[String], working_directory: &Path) -> CommandResult;
}
