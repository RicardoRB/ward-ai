//! Runs a command directly with `std::process::Command`, without a shell. The argument vector goes
//! to the OS as is, so `;`, `&&`, `|` and `$()` have no special meaning. That does not make a
//! configured command safe: whoever controls `ward.toml` controls what runs with the user's
//! privileges.

use crate::infrastructure::best_effort::best_effort;
use crate::domain::process::{CommandExecutor, CommandResult};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Instant;
use ward_native_gates::infrastructure::process::launcher;

#[derive(Default)]
pub struct ProcessCommandExecutor;

impl CommandExecutor for ProcessCommandExecutor {
    fn execute(&self, command: &[String], working_directory: &Path) -> CommandResult {
        let start = Instant::now();
        let executable = command.first().map_or("empty", String::as_str);
        prepare_report_directory(command, working_directory);
        match spawn(command, working_directory) {
            Ok(mut child) => finish(&mut child, start),
            Err(error) => {
                // The logger name of 0.12.x, so the stderr line stays the same.
                log::warn!(target: "dev.ward.infrastructure.process.ProcessCommandExecutor", "event=process-failure executable={executable} category=start-failure");
                CommandResult::could_not_start(executable, &start_failure(executable, working_directory, &error), start.elapsed())
            }
        }
    }
}

/// The options that name a report file: trivy writes `--report-path`, cargo llvm-cov `--output-path`.
const REPORT_PATH_OPTIONS: [&str; 2] = ["--report-path", "--output-path"];

/// Creates the folder of the report the command names, as 0.12.x did, so a tool can write into a
/// build folder that does not exist yet (`.ward/reports/`). A report outside the project root, or
/// directly in it, is left alone.
fn prepare_report_directory(command: &[String], working_directory: &Path) {
    let Some(report) = REPORT_PATH_OPTIONS.iter().find_map(|option| command.iter().position(|a| a == option).and_then(|at| command.get(at + 1))) else {
        return;
    };
    let root = crate::domain::paths::normalize(working_directory);
    let Some(parent) = crate::domain::paths::normalize(&root.join(report)).parent().map(Path::to_path_buf) else { return };
    if !parent.starts_with(&root) || parent == root || parent.is_dir() {
        log::info!("event=report-directory-skipped gate-report={report}");
        return;
    }
    match std::fs::create_dir_all(&parent) {
        Ok(()) => log::info!("event=report-directory-created dir={}", parent.strip_prefix(&root).unwrap_or(&parent).display()),
        Err(error) => log::warn!("event=report-directory-failed kind={:?}", error.kind()),
    }
}

fn spawn(command: &[String], working_directory: &Path) -> std::io::Result<std::process::Child> {
    let Some((executable, arguments)) = command.split_first() else {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "empty command"));
    };
    let mut command = Command::new(launcher(&resolve(executable, working_directory)));
    command.args(arguments).current_dir(working_directory).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    ward_native_gates::infrastructure::process::isolate_git(&mut command).spawn()
}

/// The JDK's text for a program that did not start, which 0.12.x reports, such as
/// `Cannot run program "tool" (in directory "/repo"): Exec failed, error: 2 (No such file or directory) `.
fn start_failure(executable: &str, working_directory: &Path, error: &std::io::Error) -> String {
    let Some(code) = error.raw_os_error() else { return error.to_string() };
    let text = error.to_string();
    let reason = text.strip_suffix(&format!(" (os error {code})")).unwrap_or(&text);
    format!("Cannot run program \"{}\" (in directory \"{}\"): Exec failed, error: {code} ({reason}) ", resolve(executable, working_directory).display(), working_directory.display())
}

/// A relative executable that contains a path separator (`./tool`) is resolved against the working
/// directory, so the behaviour does not depend on the directory Ward itself runs in.
fn resolve(executable: &str, working_directory: &Path) -> std::path::PathBuf {
    let path = Path::new(executable);
    if executable.contains('/') && !path.is_absolute() {
        crate::domain::paths::normalize(&working_directory.join(path))
    } else {
        path.to_path_buf()
    }
}

fn finish(child: &mut std::process::Child, start: Instant) -> CommandResult {
    let stdout = reader(child.stdout.take());
    let stderr = reader(child.stderr.take());
    let status = child.wait();
    let (stdout, stderr) = (collect(stdout), collect(stderr));
    match status {
        Ok(status) => CommandResult::finished(status.code().unwrap_or(-1), &stdout, &stderr, start.elapsed()),
        Err(error) => CommandResult {
            execution_error: Some("PROCESS_WAIT_FAILURE".to_owned()),
            ..CommandResult::finished(-1, &stdout, &error.to_string(), start.elapsed())
        },
    }
}

/// Reads a stream on its own thread, so a full pipe never blocks the child.
fn reader<R: Read + Send + 'static>(stream: Option<R>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut stream) = stream {
            best_effort("stream-read-failed", stream.read_to_end(&mut bytes));
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

fn collect(handle: thread::JoinHandle<String>) -> String {
    handle.join().unwrap_or_default()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn run(command: &[&str]) -> CommandResult {
        let command: Vec<String> = command.iter().map(|part| (*part).to_owned()).collect();
        ProcessCommandExecutor.execute(&command, &std::env::temp_dir())
    }

    fn command(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn the_folder_of_a_named_report_is_created_inside_the_project_only() {
        let root = std::env::temp_dir().join(format!("ward-report-dir-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        prepare_report_directory(&command(&["cargo", "llvm-cov", "--output-path", ".ward/reports/coverage.lcov"]), &root);
        assert!(root.join(".ward/reports").is_dir());
        prepare_report_directory(&command(&["trivy", "--report-path", "../ward-report-outside/report.json"]), &root);
        assert!(!root.parent().unwrap().join("ward-report-outside").exists());
        prepare_report_directory(&command(&["tool", "--output-path", "flat.lcov"]), &root);
        assert!(!root.join("flat.lcov").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn output_and_the_exit_code_are_captured() {
        let result = run(&["sh", "-c", "echo out; echo err >&2; exit 3"]);
        assert_eq!((result.exit_code, result.stdout.as_str(), result.stderr.as_str()), (3, "out\n", "err\n"));
        assert!(result.execution_error.is_none());
    }

    #[test]
    fn shell_syntax_is_passed_as_plain_text() {
        assert_eq!(run(&["echo", "a;", "b", "&&", "$HOME"]).stdout, "a; b && $HOME\n");
    }

    #[test]
    fn the_command_gets_no_stdin_and_runs_in_the_working_directory() {
        assert_eq!(run(&["sh", "-c", "cat; pwd -P"]).stdout.trim_end(), std::fs::canonicalize(std::env::temp_dir()).unwrap().to_string_lossy());
    }

    #[test]
    fn a_missing_executable_could_not_start() {
        let result = run(&["no-such-binary-xyz", "a"]);
        assert_eq!(result.exit_code, -1);
        let directory = std::env::temp_dir();
        assert_eq!(result.stderr, format!("Could not start no-such-binary-xyz: Cannot run program \"no-such-binary-xyz\" (in directory \"{}\"): Exec failed, error: 2 (No such file or directory) ", directory.display()));
        assert_eq!(result.execution_error.as_deref(), Some("PROCESS_START_FAILURE"));
    }

    #[test]
    fn an_empty_command_could_not_start() {
        let result = run(&[]);
        assert_eq!(result.stderr, "Could not start empty: empty command");
    }

    #[test]
    fn a_relative_executable_with_a_separator_is_resolved_against_the_working_directory() {
        let dir = std::env::temp_dir().join(format!("ward-cli-exec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("tool.sh");
        std::fs::write(&script, "#!/bin/sh\necho ran\n").unwrap();
        std::os::unix::fs::PermissionsExt::set_mode(&mut std::fs::metadata(&script).unwrap().permissions(), 0o755);
        std::process::Command::new("chmod").arg("+x").arg(&script).status().unwrap();
        let result = ProcessCommandExecutor.execute(&["./tool.sh".to_owned()], &dir);
        assert_eq!(result.stdout, "ran\n");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_signalled_process_has_no_exit_code() {
        assert_eq!(run(&["sh", "-c", "kill -9 $$"]).exit_code, -1);
    }
}
