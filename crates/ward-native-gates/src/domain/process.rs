//! The port through which a gate runs a build tool; tests give it a fake.

use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    /// Set when the process did not start or timed out (`PROCESS_TIMEOUT`).
    pub execution_error: Option<String>,
}

pub trait CommandRunner {
    fn run(&self, arguments: &[String], directory: &Path, limit: Duration) -> CommandOutput;
}
