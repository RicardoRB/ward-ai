//! `swift-coverage` and `android-coverage`: run the command of the check, then fail when the line
//! coverage its tool reports is below the minimum. A report that cannot be read is an execution
//! error, never a pass.

use crate::application::command_gate::CommandQualityGate;
use crate::domain::config::GateConfiguration;
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::process::CommandExecutor;
use crate::domain::project::Project;
use std::rc::Rc;
use ward_native_gates::domain::coverage::LineCoverage;
use ward_native_gates::infrastructure::coverage::{read_android_jacoco, read_llvm_cov, read_xccov};

/// The check types this module runs.
pub const TYPES: [&str; 2] = ["swift-coverage", "android-coverage"];

pub struct CoverageMinimumGate {
    check: GateConfiguration,
    executor: Rc<dyn CommandExecutor>,
}

impl CoverageMinimumGate {
    pub fn new(check: GateConfiguration, executor: Rc<dyn CommandExecutor>) -> CoverageMinimumGate {
        CoverageMinimumGate { check, executor }
    }

    /// Reads xccov's report when the command runs `xccov`, and the llvm-cov export otherwise.
    fn coverage(&self, project: &Project, stdout: &str) -> Result<LineCoverage, String> {
        if self.check.gate_type == "android-coverage" {
            read_android_jacoco(&project.root)
        } else if self.check.command.iter().any(|token| token.ends_with("xccov")) {
            read_xccov(stdout)
        } else {
            read_llvm_cov(&project.root, stdout)
        }
    }
}

impl QualityGate for CoverageMinimumGate {
    fn name(&self) -> &str {
        &self.check.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        let result = CommandQualityGate::new(&self.check.name, Rc::clone(&self.executor), self.check.command.clone()).execute(project);
        if result.status != GateStatus::Passed {
            return result;
        }
        let minimum = u64::try_from(self.check.minimum.unwrap_or(0)).unwrap_or(0);
        let (status, summary) = match self.coverage(project, &result.stdout) {
            Err(problem) => {
                log::info!("event=coverage-report-unusable gate={}", self.check.name);
                (GateStatus::ExecutionError, problem)
            }
            Ok(lines) => {
                log::info!("event=coverage-lines gate={} covered={} executable={} minimum={minimum}", self.check.name, lines.covered, lines.executable);
                if lines.below(minimum) {
                    (GateStatus::Failed, format!("Line coverage {}% is below the minimum of {minimum}%.", lines.percent()))
                } else {
                    (GateStatus::Passed, format!("Line coverage {}% meets the minimum of {minimum}%.", lines.percent()))
                }
            }
        };
        GateResult { status, summary: Some(summary), ..result }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::{CommandExecutor, CommandResult};
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::path::{Path, PathBuf};

    struct Printing(&'static str, i32);

    impl CommandExecutor for Printing {
        fn execute(&self, _: &[String], _: &Path) -> CommandResult {
            CommandResult::finished(self.1, self.0, "", std::time::Duration::ZERO)
        }
    }

    fn check(gate_type: &str, command: &[&str], minimum: i64) -> GateConfiguration {
        GateConfiguration { gate_type: gate_type.to_owned(), minimum: Some(minimum), ..GateConfiguration::simple(gate_type, true, command) }
    }

    fn project() -> Project {
        Project::new(PathBuf::from("/nowhere"), Language::Python, BuildTool::Pip, Framework::None)
    }

    const XCCOV: &str = r#"{"targets":[{"buildProductPath":"/b/App","coveredLines":6,"executableLines":10}]}"#;

    #[test]
    fn xccov_output_is_checked_against_the_minimum() {
        let run = |minimum: i64| CoverageMinimumGate::new(check("swift-coverage", &["xcrun", "xccov"], minimum), Rc::new(Printing(XCCOV, 0))).execute(&project());
        let met = run(60);
        assert_eq!((met.status, met.summary.as_deref()), (GateStatus::Passed, Some("Line coverage 60% meets the minimum of 60%.")));
        let low = run(61);
        assert_eq!((low.status, low.summary.as_deref()), (GateStatus::Failed, Some("Line coverage 60% is below the minimum of 61%.")));
    }

    #[test]
    fn an_unreadable_report_and_a_failing_command_are_never_a_pass() {
        let silent = CoverageMinimumGate::new(check("swift-coverage", &["swift", "test"], 1), Rc::new(Printing("", 0))).execute(&project());
        assert_eq!((silent.status, silent.summary.as_deref()), (GateStatus::ExecutionError, Some("The command printed no llvm-cov export path.")));
        let failing = CoverageMinimumGate::new(check("swift-coverage", &["swift", "test"], 1), Rc::new(Printing("", 1))).execute(&project());
        assert_eq!(failing.status, GateStatus::Failed);
        let android = CoverageMinimumGate::new(check("android-coverage", &["gradle", "test"], 1), Rc::new(Printing("", 0))).execute(&project());
        assert_eq!(android.status, GateStatus::ExecutionError);
        assert!(android.summary.is_some_and(|text| text.starts_with("No JaCoCo XML report was found")));
    }
}
