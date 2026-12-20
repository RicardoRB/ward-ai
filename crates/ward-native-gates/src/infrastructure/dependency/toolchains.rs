//! The inventory of any project: the source of its build tool.

use super::cargo::CargoDependencySource;
use super::dotnet::DotnetDependencySource;
use super::gradle::{GradleDependencySource, GradleLockfileOnly};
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
    lockfile_only: bool,
}

/// The Maven inventory of a gate that never starts Maven: Maven has no lockfile, so every Maven
/// project is one it could not resolve.
struct MavenWithoutBuild;

impl DependencySource for MavenWithoutBuild {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        log::info!("event=dependency-source source=maven resolve=lockfile-only usable=false");
        Err(InventoryError::new(&project.root.to_string_lossy(), "pom.xml", "Maven has no lockfile, and resolve = \"lockfile-only\" never starts Maven", "leave resolve at \"build-tool\" for this project"))
    }
}

impl ToolchainDependencies {
    pub fn new(runner: Rc<dyn CommandRunner>, offline: bool) -> ToolchainDependencies {
        ToolchainDependencies { runner, offline, lockfile_only: false }
    }

    /// Never starts Maven or Gradle: the projects that need them are reported as not resolved.
    pub fn lockfile_only(mut self) -> ToolchainDependencies {
        self.lockfile_only = true;
        self
    }

    fn source(&self, tool: BuildTool) -> Box<dyn DependencySource> {
        match tool {
            BuildTool::Maven if self.lockfile_only => Box::new(MavenWithoutBuild),
            BuildTool::Gradle if self.lockfile_only => Box::new(GradleLockfileOnly),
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
        let own = self.source(project.build_tool).read(project)?;
        if project.build_tool == BuildTool::Cargo || !project.root.join("Cargo.lock").is_file() {
            return Ok(own);
        }
        // A repository that holds Rust crates next to another build tool ships them too.
        let rust = CargoDependencySource.read(&Project { build_tool: BuildTool::Cargo, ..project.clone() })?;
        Ok(DependencyInventory::new(own.modules.into_iter().chain(rust.modules).collect()))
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
            let project = Project::new(PathBuf::from("/nonexistent-ward"), tool, false);
            let runs_a_tool = matches!(tool, BuildTool::Maven | BuildTool::Gradle);
            assert_eq!(dependencies.read(&project).is_err(), runs_a_tool, "{tool:?}");
        }
    }

    struct Counting(std::cell::Cell<usize>);

    impl CommandRunner for Counting {
        fn run(&self, _: &[String], _: &Path, _: Duration) -> CommandOutput {
            self.0.set(self.0.get() + 1);
            CommandOutput { exit_code: 0, stdout: String::new(), stderr: String::new(), execution_error: None }
        }
    }

    #[test]
    fn lockfile_only_never_starts_the_build_tool_and_names_the_project_it_could_not_resolve() {
        let root = std::env::temp_dir().join(format!("ward-lockonly-{}", std::process::id()));
        if root.exists() {
            std::fs::remove_dir_all(&root).expect("clean");
        }
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("build.gradle"), "dependencyLocking { lockAllConfigurations() }").unwrap();
        let runner = Rc::new(Counting(std::cell::Cell::new(0)));
        let dependencies = ToolchainDependencies::new(runner.clone(), false).lockfile_only();
        let unlocked = dependencies.read(&Project::new(root.clone(), BuildTool::Gradle, false)).unwrap_err();
        std::fs::write(root.join("gradle.lockfile"), "g:a:1.0=runtimeClasspath\n").unwrap();
        let locked = dependencies.read(&Project::new(root.clone(), BuildTool::Gradle, false));
        let maven = dependencies.read(&Project::new(root.clone(), BuildTool::Maven, false)).unwrap_err();
        std::fs::remove_dir_all(&root).expect("cleanup");
        assert_eq!(runner.0.get(), 0);
        assert_eq!(locked.unwrap().entry_count(), 1);
        assert_eq!((unlocked.subject.as_str(), maven.subject.as_str()), ("gradle.lockfile", "pom.xml"));
        assert!(unlocked.reason.contains("never starts Gradle") && maven.reason.contains("never starts Maven"));
    }

    #[test]
    fn rust_crates_next_to_another_build_tool_are_in_the_inventory() {
        let root = std::env::temp_dir().join(format!("ward-withcargo-{}", std::process::id()));
        if root.exists() {
            std::fs::remove_dir_all(&root).expect("clean");
        }
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("requirements.txt"), "").unwrap();
        std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n[dependencies]\nitoa = \"1\"\n").unwrap();
        std::fs::write(root.join("Cargo.lock"), "[[package]]\nname = \"itoa\"\nversion = \"1.0.0\"\nsource = \"registry+x\"\n").unwrap();
        let inventory = ToolchainDependencies::new(Rc::new(Nothing), true).read(&Project::new(root.clone(), BuildTool::Pip, false));
        std::fs::remove_dir_all(&root).expect("cleanup");
        assert_eq!(inventory.unwrap().distinct().iter().map(|id| id.name.clone()).collect::<Vec<_>>(), ["itoa"]);
    }
}
