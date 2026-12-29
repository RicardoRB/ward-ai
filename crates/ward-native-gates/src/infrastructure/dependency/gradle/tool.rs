//! Resolves a Gradle build by running the init script that Ward writes under
//! `.ward/cache/dependencies/`: it lists the resolved graph of every project and leaves the
//! project's files alone.

use super::lock_source;
use super::modules;
use super::tsv;
use crate::domain::dependency::{DependencyInventory, DependencySource, InventoryError};
use crate::domain::process::CommandRunner;
use crate::domain::project::Project;
use crate::infrastructure::dependency::resolving::ResolvingDependencySource;
use crate::infrastructure::dependency::tool_run::run;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const SCRIPT: &str = include_str!("../../../../resources/gradle/ward-dependencies.init.gradle");
const SCRIPT_NAME: &str = "ward-dependencies.init.gradle";

/// The Gradle inventory: the lockfile when it locks every configuration, otherwise the resolved
/// graph, kept under `.ward/cache/dependencies/`.
pub struct GradleDependencySource {
    graph: ResolvingDependencySource,
}

impl GradleDependencySource {
    pub fn new(runner: Rc<dyn CommandRunner>, offline: bool) -> GradleDependencySource {
        let digest: String = Sha256::digest(SCRIPT.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect();
        let identity = format!("{SCRIPT_NAME}:{digest}");
        GradleDependencySource { graph: ResolvingDependencySource::new(Box::new(GradleGraph { runner, offline }), build_files, &identity) }
    }
}

impl DependencySource for GradleDependencySource {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        match lock_source::read(project)? {
            Some(inventory) => Ok(inventory),
            None => self.graph.read(project),
        }
    }
}

/// The files that can change a resolved graph: build scripts, settings scripts,
/// `gradle.properties`, version catalogs and the wrapper properties.
fn build_files(project: &Project) -> Result<Vec<PathBuf>, InventoryError> {
    let root = &project.root;
    let scripts = modules::paths(root).into_iter().filter_map(|module| {
        let dir = modules::dir(root, &module);
        modules::build_script(&dir).map(|script| dir.join(script))
    });
    let named = ["settings.gradle", "settings.gradle.kts", "gradle.properties", "gradle/wrapper/gradle-wrapper.properties"].map(|name| root.join(name));
    let catalogs = std::fs::read_dir(root.join("gradle")).into_iter().flatten().filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.to_string_lossy().ends_with(".versions.toml"));
    scripts.chain(named).chain(catalogs).filter(|path| path.is_file()).map(Ok).collect()
}

struct GradleGraph {
    runner: Rc<dyn CommandRunner>,
    offline: bool,
}

impl GradleGraph {
    fn resolve(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        let work = project.root.join(".ward").join("cache").join("dependencies").join("gradle-run");
        let result = self.run_in(project, &work);
        if std::fs::remove_dir_all(&work).is_err() && work.exists() {
            log::warn!("event=dependency-cleanup result=failed");
        }
        result
    }

    fn run_in(&self, project: &Project, work: &Path) -> Result<DependencyInventory, InventoryError> {
        let root = project.root.to_string_lossy();
        let unwritable = || InventoryError::new(&root, ".ward/cache/dependencies", "the Gradle listing cannot be written or read", "check the permissions of the project folder");
        let output = work.join("out");
        if work.exists() {
            std::fs::remove_dir_all(work).map_err(|_| unwritable())?;
        }
        std::fs::create_dir_all(&output).map_err(|_| unwritable())?;
        let script = work.join(SCRIPT_NAME);
        std::fs::write(&script, SCRIPT).map_err(|_| unwritable())?;
        let printed = run(self.runner.as_ref(), project, &self.arguments(project, &script, &output))?;
        let texts = listing(&output).map_err(|_| unwritable())?;
        if texts.is_empty() {
            return Err(InventoryError::new(&root, "the Gradle dependency listing", "Gradle wrote no result", "run the Gradle build to see why"));
        }
        let inventory = tsv::read(&root, &texts, &|module| build_file(&project.root, module))?;
        log::debug!("event=dependency-resolved tool=gradle modules={} entries={} output={}", inventory.modules.len(), inventory.entry_count(), printed.len());
        Ok(inventory)
    }

    fn arguments(&self, project: &Project, script: &Path, output: &Path) -> Vec<String> {
        let mut arguments = vec![project.build_executable().to_owned(), "-I".to_owned(), script.to_string_lossy().into_owned(), "wardDependencies".to_owned(), "--console=plain".to_owned()];
        if self.offline {
            arguments.push("--offline".to_owned());
        }
        arguments.push("-Dorg.gradle.configuration-cache=false".to_owned());
        arguments.push(format!("-Dward.dependencies.dir={}", output.to_string_lossy()));
        arguments
    }
}

impl DependencySource for GradleGraph {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        self.resolve(project)
    }
}

/// The text of every `*.tsv` file of the folder, sorted by name.
fn listing(output: &Path) -> std::io::Result<Vec<String>> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(output)?.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.to_string_lossy().ends_with(".tsv")).collect();
    files.sort();
    files.iter().map(std::fs::read_to_string).collect()
}

/// The file a module's dependencies are declared in: its own build script, else (a subproject
/// configured from the root through `project(':name') { ... }`) the root build script, else the
/// root settings script.
fn build_file(root: &Path, module: &str) -> String {
    if let Some(script) = modules::build_script(&modules::dir(root, module)) {
        return modules::join(module, script);
    }
    let found = modules::build_script(root).into_iter().chain(["settings.gradle.kts", "settings.gradle"]).find(|name| root.join(name).is_file());
    found.unwrap_or("build.gradle").to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::CommandOutput;
    use crate::domain::project::BuildTool;
    use std::cell::RefCell;
    use std::fs;
    use std::time::Duration;

    struct Fake {
        files: Vec<(&'static str, &'static str)>,
        exit_code: i32,
        seen: RefCell<Vec<Vec<String>>>,
    }

    impl CommandRunner for Fake {
        fn run(&self, arguments: &[String], _: &Path, _: Duration) -> CommandOutput {
            self.seen.borrow_mut().push(arguments.to_vec());
            let dir = arguments.iter().find_map(|argument| argument.strip_prefix("-Dward.dependencies.dir=")).expect("output folder");
            self.files.iter().for_each(|(name, text)| fs::write(Path::new(dir).join(name), text).unwrap());
            CommandOutput { exit_code: self.exit_code, stdout: String::new(), stderr: "failed".to_owned(), execution_error: None }
        }
    }

    fn project(name: &str, files: &[(&str, &str)]) -> Project {
        let root = std::env::temp_dir().join(format!("ward-gradle-tool-{}-{name}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        for (file, content) in files {
            fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            fs::write(root.join(file), content).unwrap();
        }
        Project::new(root, BuildTool::Gradle, false)
    }

    fn source(files: Vec<(&'static str, &'static str)>, exit_code: i32, offline: bool) -> (GradleDependencySource, Rc<Fake>) {
        let fake = Rc::new(Fake { files, exit_code, seen: RefCell::new(Vec::new()) });
        (GradleDependencySource::new(fake.clone(), offline), fake)
    }

    #[test]
    fn the_listing_of_the_script_is_the_inventory_and_the_work_folder_is_removed() {
        let project = project("ok", &[("build.gradle", "")]);
        let (source, fake) = source(vec![("root.tsv", "# path=\nEDGE\truntimeClasspath\t-\tg:a:1\n"), ("notes.txt", "x")], 0, true);
        let inventory = source.read(&project).unwrap();
        let arguments = fake.seen.borrow()[0].clone();
        let left = project.root.join(".ward/cache/dependencies/gradle-run").exists();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project.root));
        assert_eq!(inventory.entry_count(), 1);
        assert!(!left);
        assert_eq!(&arguments[..2], ["gradle", "-I"]);
        assert!(arguments.contains(&"--offline".to_owned()) && arguments.contains(&"wardDependencies".to_owned()));
    }

    #[test]
    fn online_runs_leave_out_the_offline_flag() {
        let project = project("online", &[]);
        let (source, fake) = source(vec![("root.tsv", "# path=\n")], 0, false);
        source.read(&project).unwrap();
        let arguments = fake.seen.borrow()[0].clone();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project.root));
        assert!(!arguments.contains(&"--offline".to_owned()));
    }

    #[test]
    fn a_failing_tool_or_an_empty_result_is_an_error() {
        let failing = project("fail", &[]);
        let (broken, _) = source(Vec::new(), 1, false);
        let error = broken.read(&failing).unwrap_err();
        let (empty, _) = source(Vec::new(), 0, false);
        let nothing = empty.read(&failing).unwrap_err();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&failing.root));
        assert_eq!(error.reason, "it exited with status 1: failed");
        assert_eq!(nothing.reason, "Gradle wrote no result");
    }

    #[test]
    fn an_unwritable_project_folder_is_an_error() {
        // A folder below a regular file cannot be created on any platform.
        let file = std::env::temp_dir().join(format!("ward-gradle-tool-{}-file", std::process::id()));
        fs::write(&file, "").unwrap();
        let missing = Project::new(file.join("project"), BuildTool::Gradle, false);
        let (source, _) = source(Vec::new(), 0, false);
        let reason = source.read(&missing).unwrap_err().reason;
        ward_analysis_api::domain::best_effort::best_effort("temporary-file-removal-failed", fs::remove_file(&file));
        assert_eq!(reason, "the Gradle listing cannot be written or read");
    }

    #[test]
    fn the_declaring_file_is_the_build_script_or_the_settings() {
        let project = project("files", &[("app/build.gradle.kts", ""), ("settings.gradle", "")]);
        let (app, root) = (build_file(&project.root, "app"), build_file(&project.root, ""));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project.root));
        assert_eq!((app.as_str(), root.as_str()), ("app/build.gradle.kts", "settings.gradle"));
    }

    #[test]
    fn a_subproject_without_a_build_script_is_declared_in_the_root_file_that_exists() {
        let with_script = project("nobuild", &[("build.gradle", "project(':core') {}"), ("settings.gradle", "include 'core'"), ("core/src/Main.java", "")]);
        let settings_only = project("settingsonly", &[("settings.gradle.kts", "include(\"core\")")]);
        let (core, nested) = (build_file(&with_script.root, "core"), build_file(&settings_only.root, "core"));
        let _ = (fs::remove_dir_all(&with_script.root), fs::remove_dir_all(&settings_only.root));
        assert_eq!((core.as_str(), nested.as_str()), ("build.gradle", "settings.gradle.kts"));
    }

    #[test]
    fn the_findings_of_a_subproject_without_a_build_script_point_at_an_existing_file() {
        let project = project("subfiles", &[("build.gradle", "project(':core') {}"), ("settings.gradle", "include 'core'")]);
        let text = "# path=core\nEDGE\truntimeClasspath\t-\tg:a:1\n";
        let inventory = tsv::read("p", &[text.to_owned()], &|module| build_file(&project.root, module)).unwrap();
        let dependency = &inventory.modules[0].dependencies[0];
        let exists = project.root.join(&dependency.source).is_file() && project.root.join(&dependency.declared_in).is_file();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project.root));
        assert!(exists, "{} / {}", dependency.source, dependency.declared_in);
    }

    #[test]
    fn the_files_that_can_change_the_graph_are_scripts_settings_properties_catalogs_and_the_wrapper() {
        let names = ["build.gradle", "app/build.gradle.kts", "settings.gradle.kts", "gradle.properties", "gradle/libs.versions.toml", "gradle/wrapper/gradle-wrapper.properties", "gradle/notes.txt"];
        let project = project("buildfiles", &names.map(|name| (name, "")));
        let found = build_files(&project).unwrap();
        let mut relative: Vec<String> = found.iter().map(|path| path.strip_prefix(&project.root).unwrap().to_string_lossy().replace('\\', "/")).collect();
        relative.sort();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&project.root));
        assert_eq!(relative, ["app/build.gradle.kts", "build.gradle", "gradle.properties", "gradle/libs.versions.toml", "gradle/wrapper/gradle-wrapper.properties", "settings.gradle.kts"]);
    }
}
