//! Runs a build tool for the listing of a project's dependencies.

use crate::domain::dependency::InventoryError;
use crate::domain::process::{CommandOutput, CommandRunner};
use crate::domain::project::Project;
use std::time::Duration;

/// How long a build tool may take to resolve a project.
pub const LIMIT: Duration = Duration::from_secs(600);

/// Runs `arguments` in the project root and returns its standard output. Every failure is an
/// inventory error naming the executable and the first line of its error output, never the
/// argument vector or the environment.
pub fn run(runner: &dyn CommandRunner, project: &Project, arguments: &[String]) -> Result<String, InventoryError> {
    let executable = arguments.first().map_or("", String::as_str);
    log::debug!("event=dependency-tool-run executable={executable}");
    let result = runner.run(arguments, &project.root, LIMIT);
    let root = project.root.to_string_lossy();
    if let Some(error) = &result.execution_error {
        let reason = if error == "PROCESS_TIMEOUT" {
            format!("it did not finish within {} minutes", LIMIT.as_secs() / 60)
        } else {
            format!("{executable} was not found or could not be started: {}", first_line(&result.stderr))
        };
        return Err(InventoryError::new(&root, executable, &reason, &format!("install {executable} or add its wrapper to the project")));
    }
    if result.exit_code != 0 {
        let reason = format!("it exited with status {}: {}", result.exit_code, error_line(&result));
        return Err(InventoryError::new(&root, executable, &reason, &format!("make `{executable}` resolve the dependencies, then run again")));
    }
    Ok(result.stdout)
}

/// The first non-blank line of `text`, or empty.
pub fn first_line(text: &str) -> String {
    text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("").to_owned()
}

fn error_line(result: &CommandOutput) -> String {
    let stderr = first_line(&result.stderr);
    if !stderr.is_empty() {
        return stderr;
    }
    result.stdout.lines().map(str::trim).find(|line| line.starts_with("[ERROR]")).unwrap_or("no error output").to_owned()
}
