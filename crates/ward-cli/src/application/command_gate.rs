//! The gate that runs a configured command as an argument vector from the project root.

use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::node_tools;
use crate::domain::process::{CommandExecutor, CommandResult};
use crate::domain::project::Project;
use std::rc::Rc;

pub struct CommandQualityGate {
    name: String,
    executor: Rc<dyn CommandExecutor>,
    command: Vec<String>,
    /// The `uses` type whose default command runs when `command` is empty.
    default_for: Option<String>,
}

impl CommandQualityGate {
    pub fn new(name: &str, executor: Rc<dyn CommandExecutor>, command: Vec<String>) -> CommandQualityGate {
        CommandQualityGate { name: name.to_owned(), executor, command, default_for: None }
    }

    /// Runs the default command of `kind` through the package manager of the project when the command is empty.
    pub fn defaulting_to(self, kind: &str) -> CommandQualityGate {
        CommandQualityGate { default_for: Some(kind.to_owned()), ..self }
    }

    fn resolved(&self, project: &Project) -> Vec<String> {
        let default = self.default_for.as_deref().filter(|_| self.command.is_empty());
        match default.and_then(|kind| node_tools::default_command(kind, project.build_tool)) {
            Some(command) => {
                log::debug!("event=default-command gate={} type={}", self.name, default.unwrap_or_default());
                command
            }
            None => self.command.clone(),
        }
    }
}

impl QualityGate for CommandQualityGate {
    fn name(&self) -> &str {
        &self.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        let command = self.resolved(project);
        from_process(&self.name, &command, self.executor.execute(&command, &project.root))
    }
}

/// Unavailable when the executable could not start, an execution error when the run failed
/// otherwise, and passed or failed by exit code.
fn from_process(name: &str, command: &[String], result: CommandResult) -> GateResult {
    let status = match result.execution_error.as_deref().filter(|error| !error.trim().is_empty()) {
        Some(error) if result.exit_code == -1 && (error.starts_with("PROCESS_START_FAILURE") || !error.contains('_')) => {
            GateStatus::Unavailable
        }
        Some(_) => GateStatus::ExecutionError,
        None if result.succeeded() => GateStatus::Passed,
        None => GateStatus::Failed,
    };
    GateResult {
        command: command.to_vec(),
        exit_code: result.exit_code,
        duration: result.duration,
        stdout: result.stdout,
        stderr: result.stderr,
        summary: result.execution_error.filter(|error| !error.trim().is_empty()),
        ..GateResult::new(name, status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    struct Fake(CommandResult);

    impl CommandExecutor for Fake {
        fn execute(&self, _: &[String], _: &Path) -> CommandResult {
            self.0.clone()
        }
    }

    fn run(result: CommandResult) -> GateResult {
        use crate::domain::project::{BuildTool, Framework, Language};
        let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None);
        CommandQualityGate::new("g", Rc::new(Fake(result)), vec!["tool".into(), "-x".into()]).execute(&project)
    }

    fn failing(code: i32, error: &str) -> CommandResult {
        CommandResult { execution_error: Some(error.to_owned()), ..CommandResult::finished(code, "", "", Duration::ZERO) }
    }

    #[test]
    fn the_exit_code_decides_passed_or_failed_and_the_output_is_kept() {
        let passed = run(CommandResult::finished(0, "out", "err", Duration::from_millis(7)));
        assert_eq!((passed.status, passed.stdout.as_str(), passed.stderr.as_str()), (GateStatus::Passed, "out", "err"));
        assert_eq!((passed.command.clone(), passed.duration, passed.summary.clone()), (vec!["tool".to_owned(), "-x".to_owned()], Duration::from_millis(7), None));
        let failed = run(CommandResult::finished(3, "", "", Duration::ZERO));
        assert_eq!((failed.status, failed.exit_code), (GateStatus::Failed, 3));
    }

    #[test]
    fn a_process_that_could_not_start_is_unavailable() {
        let result = run(CommandResult::could_not_start("tool", "no such file", Duration::ZERO));
        assert_eq!((result.status, result.exit_code), (GateStatus::Unavailable, -1));
        assert_eq!(result.stderr, "Could not start tool: no such file");
        assert_eq!(result.summary.as_deref(), Some("PROCESS_START_FAILURE"));
        assert_eq!(run(failing(-1, "weird")).status, GateStatus::Unavailable);
    }

    #[test]
    fn other_execution_errors_are_execution_errors() {
        assert_eq!(run(failing(-3, "PROCESS_TIMEOUT")).status, GateStatus::ExecutionError);
        assert_eq!(run(failing(-1, "PROCESS_TIMEOUT")).status, GateStatus::ExecutionError);
        assert_eq!(run(failing(0, "   ")).status, GateStatus::Passed);
    }

    struct Recorder(std::cell::RefCell<Vec<(Vec<String>, PathBuf)>>);

    impl CommandExecutor for Recorder {
        fn execute(&self, command: &[String], directory: &Path) -> CommandResult {
            self.0.borrow_mut().push((command.to_vec(), directory.to_path_buf()));
            CommandResult::finished(0, "", "", Duration::ZERO)
        }
    }

    #[test]
    fn an_empty_command_runs_the_default_of_its_type_and_an_explicit_one_wins() {
        use crate::domain::project::{BuildTool, Framework, Language};
        let project = Project::new(PathBuf::from("/p"), Language::TypeScript, BuildTool::Pnpm, Framework::None);
        let recorder = Rc::new(Recorder(std::cell::RefCell::default()));
        CommandQualityGate::new("t", recorder.clone(), vec![]).defaulting_to("tsc").execute(&project);
        CommandQualityGate::new("t", recorder.clone(), vec!["tsc".into(), "-b".into()]).defaulting_to("tsc").execute(&project);
        let runs: Vec<String> = recorder.0.borrow().iter().map(|(command, _)| command.join(" ")).collect();
        assert_eq!(runs, ["pnpm exec tsc --noEmit --pretty false", "tsc -b"]);
    }

    #[test]
    fn the_gate_is_named_after_its_check() {
        let gate = CommandQualityGate::new("lint", Rc::new(Fake(CommandResult::finished(0, "", "", Duration::ZERO))), vec![]);
        assert_eq!(gate.name(), "lint");
    }
}
