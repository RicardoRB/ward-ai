//! The inventory from Gradle lockfiles, right only when the build locks every configuration and
//! every project has a lockfile.

use super::declarations::GradleDeclarations;
use super::{lockfiles, modules};
use crate::domain::dependency::{DependencyInventory, DependencySource, Ecosystem, InventoryError, ModuleDependencies, PackageId};
use crate::domain::module_builder::ModuleBuilder;
use crate::domain::project::Project;
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static LOCK_ALL: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"lockAllConfigurations\s*\(\s*\)"));
/// The parts of a locked coordinate: group, name and version.
const COORDINATE_PARTS: usize = 3;
const CONVENTION_SUFFIXES: [&str; 4] = [".kts", ".gradle", ".kt", ".groovy"];

/// The Gradle inventory of a gate that never starts Gradle: the lockfiles, or an error that names
/// the project as not resolved when the build does not lock every configuration.
pub struct GradleLockfileOnly;

impl DependencySource for GradleLockfileOnly {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        let root = project.root.to_string_lossy();
        read(project)?.ok_or_else(|| {
            log::info!("event=dependency-source source=gradle-lock resolve=lockfile-only usable=false");
            InventoryError::new(&root, "gradle.lockfile", "the build does not lock every configuration, and resolve = \"lockfile-only\" never starts Gradle", "lock every configuration (`dependencyLocking { lockAllConfigurations() }` and `gradle dependencies --write-locks`) or leave resolve at \"build-tool\"")
        })
    }
}

/// The inventory, or `None` so that the build tool resolves the project.
pub fn read(project: &Project) -> Result<Option<DependencyInventory>, InventoryError> {
    let root = &project.root;
    let found = modules::paths(root);
    if !locks_everything(root, &found) || !found.iter().all(|module| lockfiles::exists(&modules::dir(root, module))) {
        log::debug!("event=dependency-source source=gradle-lock usable=false");
        return Ok(None);
    }
    let declarations = GradleDeclarations::new(root);
    let mut built = Vec::new();
    for module in &found {
        built.push(module_of(project, module, &declarations)?);
    }
    let inventory = DependencyInventory::new(built);
    log::debug!("event=dependency-source source=gradle-lock modules={} entries={}", inventory.modules.len(), inventory.entry_count());
    Ok(Some(inventory))
}

fn locks_everything(root: &Path, found: &[String]) -> bool {
    let mut scripts: Vec<PathBuf> = found
        .iter()
        .filter_map(|module| {
            let dir = modules::dir(root, module);
            modules::build_script(&dir).map(|name| dir.join(name))
        })
        .collect();
    scripts.push(root.join("settings.gradle"));
    scripts.push(root.join("settings.gradle.kts"));
    scripts.extend(convention_sources(root));
    scripts.iter().any(|file| std::fs::read_to_string(file).is_ok_and(|text| LOCK_ALL.is_match(&text)))
}

/// The Gradle and Kotlin sources of buildSrc and build-logic, where conventions often live.
fn convention_sources(root: &Path) -> Vec<PathBuf> {
    ["buildSrc", "build-logic"].iter().flat_map(|name| files_below(&root.join(name))).filter(|file| CONVENTION_SUFFIXES.iter().any(|suffix| file.to_string_lossy().ends_with(suffix))).collect()
}

fn files_below(dir: &Path) -> Vec<PathBuf> {
    let Ok(listed) = std::fs::read_dir(dir) else { return Vec::new() };
    listed.filter_map(Result::ok).map(|entry| entry.path()).flat_map(|path| if path.is_dir() { files_below(&path) } else { vec![path] }).collect()
}

fn module_of(project: &Project, module: &str, declarations: &GradleDeclarations) -> Result<ModuleDependencies, InventoryError> {
    let root = project.root.to_string_lossy();
    let dir = modules::dir(&project.root, module);
    let script = modules::build_script(&dir);
    let (names, script_path): (BTreeSet<String>, String) = script.map_or((BTreeSet::new(), String::new()), |name| (declarations.declared(&dir.join(name)), modules::join(module, name)));
    let mut builder = ModuleBuilder::new(&lockfiles::source(&dir, module), false);
    let mut seen = HashSet::new();
    for (coordinate, configurations) in lockfiles::read(&root, &dir)? {
        let mut parts = coordinate.splitn(COORDINATE_PARTS, ':');
        let (group, name, version) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let id = PackageId::new(Ecosystem::Maven, &format!("{group}:{name}"), version);
        let scope = lockfiles::scope(&configurations);
        builder.add(&id, !version.ends_with("-SNAPSHOT")).scope(&id, scope).line(&id, lockfiles::line(&dir, &coordinate));
        configurations.iter().for_each(|configuration| {
            builder.configuration(&id, configuration);
        });
        if !script_path.is_empty() && names.contains(&id.name) && seen.insert(id.clone()) {
            builder.direct(&id, scope, &script_path);
        }
    }
    builder.build(module).map_err(|reason| InventoryError::new(&root, "gradle.lockfile", &reason, "run `gradle dependencies --write-locks`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_patterns_compile() {
        assert!(LOCK_ALL.compiled());
    }
    use crate::domain::project::BuildTool;
    use std::fs;

    fn project(files: &[(&str, &str)]) -> Project {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-gradle-src-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        for (name, content) in files {
            fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            fs::write(root.join(name), content).unwrap();
        }
        Project::new(root, BuildTool::Gradle, false)
    }

    #[test]
    fn a_build_that_does_not_lock_everything_is_left_to_the_tool() {
        let unlocked = project(&[("build.gradle", "dependencies {}"), ("gradle.lockfile", "g:a:1=x\n")]);
        let partial = project(&[("build.gradle", "dependencyLocking { lockAllConfigurations() }"), ("app/build.gradle", ""), ("gradle.lockfile", "g:a:1=x\n")]);
        let (first, second) = (read(&unlocked).unwrap(), read(&partial).unwrap());
        let _ = (fs::remove_dir_all(&unlocked.root), fs::remove_dir_all(&partial.root));
        assert!(first.is_none() && second.is_none());
    }

    #[test]
    fn convention_plugins_can_lock_every_configuration() {
        let locked = project(&[("build.gradle", "plugins {}"), ("buildSrc/src/main/kotlin/c.gradle.kts", "dependencyLocking { lockAllConfigurations () }"), ("buildSrc/notes.txt", "x"), ("gradle.lockfile", "g:a:1.0-SNAPSHOT=runtimeClasspath\n")]);
        let inventory = read(&locked).unwrap().expect("locked");
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&locked.root));
        assert_eq!(inventory.entry_count(), 1);
    }

    #[test]
    fn a_broken_lockfile_is_an_error() {
        let broken = project(&[("build.gradle", "lockAllConfigurations()"), ("gradle.lockfile", "nonsense\n")]);
        let error = read(&broken).unwrap_err();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&broken.root));
        assert_eq!(error.subject, "gradle.lockfile");
    }
}
