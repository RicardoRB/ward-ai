//! Runs the Maven dependency plugin for the TGF tree of the reactor.

use super::modules::MavenModules;
use super::tgf;
use crate::domain::dependency::{DependencyInventory, DependencySource, InventoryError};
use crate::domain::process::CommandRunner;
use crate::infrastructure::dependency::resolving::ResolvingDependencySource;
use crate::infrastructure::dependency::tool_run::run;
use std::path::{Path, PathBuf};
use crate::domain::project::Project;
use std::rc::Rc;
pub const PLUGIN_VERSION: &str = "3.11.0";

/// The Maven inventory: the resolved graph, kept under `.ward/cache/dependencies/`.
pub struct MavenDependencySource {
    graph: ResolvingDependencySource,
}

impl MavenDependencySource {
    pub fn new(runner: Rc<dyn CommandRunner>, offline: bool) -> MavenDependencySource {
        let identity = format!("maven-dependency-plugin:{PLUGIN_VERSION}:tree:tgf:verbose");
        MavenDependencySource { graph: ResolvingDependencySource::new(Box::new(MavenGraph::new(runner, offline)), build_files, &identity) }
    }
}

impl DependencySource for MavenDependencySource {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        self.graph.read(project)
    }
}

/// Every POM of the reactor and the regular files below `.mvn`.
fn build_files(project: &Project) -> Result<Vec<PathBuf>, InventoryError> {
    let mut files = MavenModules::read(&project.root)?.poms;
    files.extend(mvn_files(&project.root.join(".mvn")));
    Ok(files)
}

fn mvn_files(folder: &Path) -> Vec<PathBuf> {
    let Ok(listed) = std::fs::read_dir(folder) else { return Vec::new() };
    listed.filter_map(Result::ok).map(|entry| entry.path()).flat_map(|path| if path.is_dir() { mvn_files(&path) } else { vec![path] }).collect()
}

struct MavenGraph {
    runner: Rc<dyn CommandRunner>,
    offline: bool,
}

impl MavenGraph {
    fn new(runner: Rc<dyn CommandRunner>, offline: bool) -> MavenGraph {
        MavenGraph { runner, offline }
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

impl DependencySource for MavenGraph {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        let modules = MavenModules::read(&project.root)?;
        let output = run(self.runner.as_ref(), project, &self.arguments(project))?;
        let inventory = tgf::read(&project.root.to_string_lossy(), &output, &modules.path_map())?;
        log::debug!("event=dependency-resolved tool=maven modules={} entries={}", inventory.modules.len(), inventory.entry_count());
        Ok(inventory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::CommandOutput;
    use crate::domain::project::BuildTool;
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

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
        Project::new(PathBuf::from("/nowhere"), BuildTool::Maven, false)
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
        let source = MavenGraph::new(Rc::new(Fake { output: output(0, "", "", None), seen: RefCell::new(Vec::new()) }), true);
        let arguments = source.arguments(&Project { wrapper: true, ..project() });
        assert_eq!(
            arguments,
            vec!["./mvnw", "--batch-mode", "--no-transfer-progress", "--offline", "org.apache.maven.plugins:maven-dependency-plugin:3.11.0:tree", "-DoutputType=tgf", "-Dverbose"]
        );
        let online = MavenGraph::new(Rc::new(Fake { output: output(0, "", "", None), seen: RefCell::new(Vec::new()) }), false);
        assert!(!online.arguments(&project()).contains(&"--offline".to_owned()));
    }

    #[test]
    fn the_files_that_can_change_the_graph_are_every_pom_and_everything_below_mvn() {
        let root = std::env::temp_dir().join(format!("ward-maven-buildfiles-{}", std::process::id()));
        if root.exists() {
            std::fs::remove_dir_all(&root).expect("clean");
        }
        std::fs::create_dir_all(root.join(".mvn/nested")).unwrap();
        std::fs::write(root.join("pom.xml"), "<project><artifactId>a</artifactId></project>").unwrap();
        std::fs::write(root.join(".mvn/jvm.config"), "").unwrap();
        std::fs::write(root.join(".mvn/nested/extensions.xml"), "").unwrap();
        let found = build_files(&Project::new(root.clone(), BuildTool::Maven, false)).unwrap();
        let mut relative: Vec<String> = found.iter().map(|path| path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/")).collect();
        relative.sort();
        std::fs::remove_dir_all(&root).expect("cleanup");
        assert_eq!(relative, [".mvn/jvm.config", ".mvn/nested/extensions.xml", "pom.xml"]);
    }
}
