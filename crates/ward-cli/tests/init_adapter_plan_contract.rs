//! What `ward init --dry-run` plans for the Maven and Gradle build files and the Git quality hooks is
//! exactly what applying writes, on a fresh project and on a re-run.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_cli::application::init::service::InitService;
use ward_cli::domain::agent::{FileAction, PlannedFileChange};
use ward_cli::domain::init::hooks::{HookPlacement, QualityHooks};
use ward_cli::domain::init::{GateOption, InitEnvironment, Preset, ToolchainSetup};
use ward_cli::domain::project::{BuildTool, Framework, Language, Project, Toolchain};
use ward_cli::infrastructure::agent::integrations;
use ward_cli::infrastructure::init::{FileConfigurationStorage, GitQualityHooks, JvmSetup, OwnedSectionWriter};
use ward_cli::infrastructure::process::ProcessCommandExecutor;
use ward_cli::infrastructure::project::FileSystemProjectDiscovery;

/// A temporary directory, removed when dropped.
struct Directory(PathBuf);

impl Directory {
    fn new() -> Directory {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-init-plan-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create");
        Directory(fs::canonicalize(dir).expect("temp dir"))
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct NoEnvironment;

impl InitEnvironment for NoEnvironment {
    fn openapi_spec(&self, _root: &Path) -> Option<String> {
        None
    }

    fn fastapi_app(&self, _root: &Path) -> Option<String> {
        None
    }

    fn has_release_tag(&self, _root: &Path) -> bool {
        false
    }
}

/// The gates the strict preset selects for `project`, as init resolves them.
fn strict_gates(project: &Project) -> Vec<GateOption> {
    let executor = Rc::new(ProcessCommandExecutor);
    let setups: Vec<(Toolchain, Box<dyn ToolchainSetup>)> = vec![(Toolchain::Jvm, Box::new(JvmSetup::new(executor.clone())))];
    let service = InitService::new(setups, Box::new(NoEnvironment), Box::new(FileConfigurationStorage), Box::new(OwnedSectionWriter), Rc::from(integrations()), Box::new(GitQualityHooks::new(executor)), Rc::new(FileSystemProjectDiscovery));
    let ids = service.preset_gates(Preset::Strict, project, &[]).expect("strict gates");
    ids.iter().map(|id| service.gate(project, id).unwrap_or_else(|error| panic!("{id}: {error}"))).collect()
}

/// Every regular file under `root` outside `.git/objects`, by path, with its content.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("read dir") {
            let path = entry.expect("entry").path();
            if path.ends_with(".git/objects") {
                continue;
            }
            if path.is_dir() {
                walk(&path, files);
            } else {
                files.insert(path.clone(), fs::read(&path).expect("read"));
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(root, &mut files);
    files
}

/// Plans, checks that planning wrote nothing, applies, and checks that the files that changed are
/// exactly the plan's writing entries.
fn assert_plan_matches(root: &Path, state: &str, plan: &dyn Fn() -> Vec<PlannedFileChange>, apply: &dyn Fn()) {
    let before = snapshot(root);
    let planned: BTreeMap<PathBuf, FileAction> = plan().into_iter().filter(|change| change.action.writes()).map(|change| (change.file, change.action)).collect();
    assert_eq!(snapshot(root), before, "{state}: planning must not write");
    apply();
    let after = snapshot(root);
    let mut changed = BTreeMap::new();
    for (file, content) in &after {
        match before.get(file) {
            None => drop(changed.insert(file.clone(), FileAction::Create)),
            Some(previous) if previous != content => drop(changed.insert(file.clone(), FileAction::Modify)),
            Some(_) => {}
        }
    }
    for file in before.keys().filter(|file| !after.contains_key(*file)) {
        changed.insert(file.clone(), FileAction::Remove);
    }
    assert_eq!(changed, planned, "{state}: applied changes");
}

/// A fresh run, which writes, and a re-run must both match their plans.
fn assert_plan_matches_twice(root: &Path, plan: &dyn Fn() -> Vec<PlannedFileChange>, apply: &dyn Fn()) {
    assert!(plan().iter().any(|change| change.action.writes()), "the fresh run plans no write");
    assert_plan_matches(root, "fresh run", plan, apply);
    assert_plan_matches(root, "re-run", plan, apply);
}

fn assert_build_file_matches_plan(directory: &Directory, project: &Project, preset: Option<Preset>) {
    let setup = JvmSetup::new(Rc::new(ProcessCommandExecutor));
    let gates = strict_gates(project);
    assert!(!gates.is_empty(), "the strict preset selects no gate");
    assert_plan_matches_twice(
        &directory.0,
        &|| setup.plan_build(project, &gates, preset, &mut |_| false).expect("plan"),
        &|| drop(setup.apply_build(project, &gates, preset, &mut |_| false).expect("apply")),
    );
}

#[test]
fn the_maven_build_file_matches_its_plan() {
    let directory = Directory::new();
    directory.write("pom.xml", "<project><modelVersion>4.0.0</modelVersion></project>");
    let project = Project::new(directory.0.clone(), Language::Java, BuildTool::Maven, Framework::None);
    assert_build_file_matches_plan(&directory, &project, Some(Preset::Strict));
}

#[test]
fn the_gradle_build_file_matches_its_plan() {
    let directory = Directory::new();
    directory.write("build.gradle.kts", "plugins { java }\n");
    let project = Project::new(directory.0.clone(), Language::Kotlin, BuildTool::Gradle, Framework::None);
    assert_build_file_matches_plan(&directory, &project, None);
}

#[test]
fn the_hooks_match_their_plan_beside_a_user_hook_and_after_an_install() {
    let directory = Directory::new();
    let status = ward_native_gates::infrastructure::process::git_command().args(["init", "-q"]).current_dir(&directory.0).status().expect("git init");
    assert!(status.success(), "git init");
    directory.write(".git/hooks/pre-commit", "#!/bin/sh\necho user\n");
    let project = Project::new(directory.0.clone(), Language::Java, BuildTool::Maven, Framework::None);
    let hooks = GitQualityHooks::new(Rc::new(ProcessCommandExecutor));
    let placement = HookPlacement::default();
    assert_plan_matches_twice(&directory.0, &|| hooks.plan(&project, &placement), &|| drop(hooks.apply(&project, &placement).expect("apply")));
    assert!(fs::read_to_string(directory.0.join(".git/hooks/pre-commit")).expect("hook").contains("echo user"), "the user hook is kept");
}
