//! The inventory of any project: the source of its build tool.

use super::cargo::CargoDependencySource;
use super::dotnet::DotnetDependencySource;
use super::gradle::GradleDependencySource;
use super::maven::MavenDependencySource;
use super::node::NodeDependencySource;
use super::python::PythonDependencySource;
use super::swift::SwiftDependencySource;
use crate::domain::dependency::{DependencyInventory, DependencySource, InventoryError};
use crate::domain::process::CommandRunner;
use crate::domain::project::{BuildTool, Project};
use std::rc::Rc;

pub struct ToolchainDependencies {
    runner: Rc<dyn CommandRunner>,
    offline: bool,
}

impl ToolchainDependencies {
    pub fn new(runner: Rc<dyn CommandRunner>, offline: bool) -> ToolchainDependencies {
        ToolchainDependencies { runner, offline }
    }

    fn source(&self, tool: BuildTool) -> Box<dyn DependencySource> {
        match tool {
            BuildTool::Maven => Box::new(MavenDependencySource::new(Rc::clone(&self.runner), self.offline)),
            BuildTool::Gradle => Box::new(GradleDependencySource::new(Rc::clone(&self.runner), self.offline)),
            BuildTool::Npm | BuildTool::Pnpm | BuildTool::Yarn | BuildTool::Bun => Box::new(NodeDependencySource),
            BuildTool::Uv | BuildTool::Poetry | BuildTool::Pip => Box::new(PythonDependencySource),
            BuildTool::Cargo => Box::new(CargoDependencySource),
            BuildTool::SwiftPm | BuildTool::Xcode => Box::new(SwiftDependencySource),
            BuildTool::Dotnet => Box::new(DotnetDependencySource),
        }
    }
}

impl DependencySource for ToolchainDependencies {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        self.source(project.build_tool).read(project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::CommandOutput;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    struct Nothing;

    impl CommandRunner for Nothing {
        fn run(&self, _: &[String], _: &Path, _: Duration) -> CommandOutput {
            CommandOutput { exit_code: 0, stdout: String::new(), stderr: String::new(), execution_error: None }
        }
    }

    #[test]
    fn build_tools_that_run_a_command_fail_without_it_and_the_others_read_lockfiles() {
        let tools = [BuildTool::Maven, BuildTool::Gradle, BuildTool::Npm, BuildTool::Pnpm, BuildTool::Yarn, BuildTool::Bun, BuildTool::Uv, BuildTool::Poetry, BuildTool::Pip, BuildTool::Cargo, BuildTool::SwiftPm, BuildTool::Xcode, BuildTool::Dotnet];
        let dependencies = ToolchainDependencies::new(Rc::new(Nothing), true);
        for tool in tools {
            let project = Project { root: PathBuf::from("/nonexistent-ward"), build_tool: tool, wrapper: false };
            let runs_a_tool = matches!(tool, BuildTool::Maven | BuildTool::Gradle);
            assert_eq!(dependencies.read(&project).is_err(), runs_a_tool, "{tool:?}");
        }
    }
}
