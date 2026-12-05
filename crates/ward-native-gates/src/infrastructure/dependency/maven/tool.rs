//! Runs the Maven dependency plugin for the TGF tree of the reactor.

use super::modules::MavenModules;
use super::tgf;
use crate::domain::dependency::{DependencyInventory, DependencySource, InventoryError};
use crate::domain::process::{CommandOutput, CommandRunner};
use crate::domain::project::Project;
use std::rc::Rc;
use std::time::Duration;

pub const PLUGIN_VERSION: &str = "3.11.0";
/// How long a build tool may take to resolve a project.
pub const LIMIT: Duration = Duration::from_secs(600);

pub struct MavenDependencySource {
    runner: Rc<dyn CommandRunner>,
    offline: bool,
}

impl MavenDependencySource {
    pub fn new(runner: Rc<dyn CommandRunner>, offline: bool) -> MavenDependencySource {
        MavenDependencySource { runner, offline }
    }

    fn arguments(&self, project: &Project) -> Vec<String> {
        let mut arguments = vec![project.build_executable().to_owned(), "--batch-mode".to_owned(), "--no-transfer-progress".to_owned()];
        if self.offline {
            arguments.push("--offline".to_owned());
        }
        arguments.push(format!("org.apache.maven.plugins:maven-dependency-plugin:{PLUGIN_VERSION}:tree"));
        arguments.push("-DoutputType=tgf".to_owned());
        arguments.push("-Dverbose".to_owned());
        arguments
    }
}

impl DependencySource for MavenDependencySource {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        let modules = MavenModules::read(&project.root)?;
        let output = run(self.runner.as_ref(), project, &self.arguments(project))?;
        let inventory = tgf::read(&project.root.to_string_lossy(), &output, &modules.path_map())?;
        log::debug!("event=dependency-resolved tool=maven modules={} entries={}", inventory.modules.len(), inventory.entry_count());
        Ok(inventory)
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::BuildTool;
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    struct Fake {
        output: CommandOutput,
        seen: RefCell<Vec<Vec<String>>>,
    }

    impl CommandRunner for Fake {
        fn run(&self, arguments: &[String], _: &Path, _: Duration) -> CommandOutput {
            self.seen.borrow_mut().push(arguments.to_vec());
            self.output.clone()
        }
    }

    fn output(exit_code: i32, stdout: &str, stderr: &str, error: Option<&str>) -> CommandOutput {
        CommandOutput { exit_code, stdout: stdout.to_owned(), stderr: stderr.to_owned(), execution_error: error.map(str::to_owned) }
    }

    fn project() -> Project {
        Project { root: PathBuf::from("/nowhere"), build_tool: BuildTool::Maven, wrapper: false }
    }

    fn failure(result: CommandOutput) -> InventoryError {
        let fake = Fake { output: result, seen: RefCell::new(Vec::new()) };
        run(&fake, &project(), &["mvn".to_owned()]).unwrap_err()
    }

    #[test]
    fn a_tool_that_cannot_start_times_out_or_fails_says_which() {
        assert_eq!(failure(output(-1, "", "\n boom \n", Some("PROCESS_START"))).reason, "mvn was not found or could not be started: boom");
        assert_eq!(failure(output(-1, "", "", Some("PROCESS_TIMEOUT"))).reason, "it did not finish within 10 minutes");
        assert_eq!(failure(output(1, "[INFO] x\n[ERROR] bad\n", "", None)).reason, "it exited with status 1: [ERROR] bad");
        assert_eq!(failure(output(1, "", "stderr line", None)).reason, "it exited with status 1: stderr line");
        assert_eq!(failure(output(2, "", "", None)).reason, "it exited with status 2: no error output");
    }

    #[test]
    fn the_command_is_the_dependency_plugin_with_the_offline_flag() {
        let source = MavenDependencySource::new(Rc::new(Fake { output: output(0, "", "", None), seen: RefCell::new(Vec::new()) }), true);
        let arguments = source.arguments(&Project { wrapper: true, ..project() });
        assert_eq!(
            arguments,
            vec!["./mvnw", "--batch-mode", "--no-transfer-progress", "--offline", "org.apache.maven.plugins:maven-dependency-plugin:3.11.0:tree", "-DoutputType=tgf", "-Dverbose"]
        );
        let online = MavenDependencySource::new(Rc::new(Fake { output: output(0, "", "", None), seen: RefCell::new(Vec::new()) }), false);
        assert!(!online.arguments(&project()).contains(&"--offline".to_owned()));
    }
}
