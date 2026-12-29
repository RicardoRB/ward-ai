//! The Python inventory of a project, from `uv.lock`, `poetry.lock` or pinned requirements.

use super::lock::PythonLock;
use super::manifest::PythonManifest;
use super::{pip, poetry, uv, workspace};
use crate::infrastructure::dependency::lock_files::{relative as lock_relative, root_with};
use crate::domain::dependency::{DependencyInventory, DependencySource, InventoryError, ModuleDependencies, PackageId};
use crate::domain::module_builder::ModuleBuilder;
use crate::domain::project::{BuildTool, Project};
use std::collections::{HashSet, VecDeque};
use std::path::Path;

const UV_LOCK: &str = "uv.lock";
const POETRY_LOCK: &str = "poetry.lock";

#[derive(Default)]
pub struct PythonDependencySource;

impl DependencySource for PythonDependencySource {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        let inventory = match project.build_tool {
            BuildTool::Uv => locked(project, UV_LOCK, "uv lock"),
            BuildTool::Poetry => locked(project, POETRY_LOCK, "poetry lock"),
            _ => pip::read(&project.root),
        }?;
        log::debug!("event=dependency-source tool={:?} modules={} entries={}", project.build_tool, inventory.modules.len(), inventory.entry_count());
        Ok(inventory)
    }
}

fn locked(found: &Project, lock_name: &str, fix: &str) -> Result<DependencyInventory, InventoryError> {
    let root = found.root.as_path();
    let project = root.to_string_lossy().into_owned();
    let mut members = vec![PythonManifest::read(root, root)?];
    if lock_name == UV_LOCK {
        for dir in workspace::members(root) {
            members.push(PythonManifest::read(root, &dir)?);
        }
    }
    let lock_file = root_with(found, &[lock_name]).join(lock_name);
    if !lock_file.is_file() {
        return no_lockfile(&project, lock_name, fix, &members);
    }
    let label = lock_relative(root, &lock_file);
    let lock = parse(&project, &lock_file, &label, fix)?;
    let modules: Result<Vec<ModuleDependencies>, InventoryError> = members.iter().map(|member| module(&project, &lock, &label, fix, member)).collect();
    Ok(DependencyInventory::new(modules?))
}

fn no_lockfile(project: &str, lock_name: &str, fix: &str, members: &[PythonManifest]) -> Result<DependencyInventory, InventoryError> {
    if members.iter().any(PythonManifest::declares_packages) {
        return Err(InventoryError::new(project, lock_name, "the project declares dependencies and has no lockfile", &format!("run `{fix}`")));
    }
    Ok(DependencyInventory::new(members.iter().map(|member| ModuleDependencies::new(&member.path, Vec::new())).collect()))
}

fn parse(project: &str, file: &Path, label: &str, fix: &str) -> Result<PythonLock, InventoryError> {
    let text = std::fs::read_to_string(file).map_err(|_| InventoryError::new(project, label, "it cannot be read", "check the file's permissions"))?;
    let read = if label.ends_with(UV_LOCK) { uv::read(&text) } else { poetry::read(&text) };
    read.map_err(|reason| InventoryError::new(project, label, &reason, &format!("run `{fix}` with a supported version")))
}

fn module(project: &str, lock: &PythonLock, label: &str, fix: &str, member: &PythonManifest) -> Result<ModuleDependencies, InventoryError> {
    let mut builder = ModuleBuilder::new(label, true);
    let directs = lock.directs.get(&member.lock_key);
    let mut seeds = Vec::new();
    for (name, scope) in &member.declared {
        let Some(resolved) = directs.and_then(|directs| directs.get(name)) else {
            let reason = format!("the lockfile has no entry for {name} declared in {}", member.manifest);
            return Err(InventoryError::new(project, label, &reason, &format!("run `{fix}`")));
        };
        for id in &resolved.ids {
            if resolved.member {
                builder.scope(id, *scope);
            } else {
                builder.direct(id, *scope, &member.manifest);
            }
            seeds.push(id.clone());
        }
    }
    reach(&mut builder, lock, seeds);
    builder.build(&member.path).map_err(|reason| InventoryError::new(project, label, &reason, &format!("run `{fix}`")))
}

fn reach(builder: &mut ModuleBuilder, lock: &PythonLock, seeds: Vec<PackageId>) {
    let mut work: VecDeque<PackageId> = seeds.into();
    let mut seen = HashSet::new();
    while let Some(id) = work.pop_front() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let locked = lock.packages.get(&id);
        builder.add(&id, locked.is_none_or(|locked| locked.released));
        for child in locked.into_iter().flat_map(|locked| &locked.requires) {
            builder.edge(&id, child);
            work.push_back(child.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn read(tool: BuildTool, files: &[(&str, &str)]) -> Result<DependencyInventory, InventoryError> {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-py-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(&root).unwrap();
        for (name, content) in files {
            fs::write(root.join(name), content).unwrap();
        }
        let result = PythonDependencySource.read(&Project::new(root.clone(), tool, false));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        result
    }

    const MANIFEST: (&str, &str) = ("pyproject.toml", "[project]\nname = \"app\"\ndependencies = [\"a\"]\n");

    fn reason(tool: BuildTool, files: &[(&str, &str)]) -> String {
        let error = read(tool, files).unwrap_err();
        format!("{}|{}", error.subject, error.reason)
    }

    #[test]
    fn a_project_with_dependencies_needs_a_lockfile_or_pins() {
        assert_eq!(reason(BuildTool::Uv, &[MANIFEST]), "uv.lock|the project declares dependencies and has no lockfile");
        assert_eq!(reason(BuildTool::Poetry, &[MANIFEST]), "poetry.lock|the project declares dependencies and has no lockfile");
        assert_eq!(reason(BuildTool::Pip, &[MANIFEST]), "requirements.txt|the project declares dependencies and has no pinned requirements file");
    }

    #[test]
    fn a_project_without_dependencies_has_an_empty_module() {
        for tool in [BuildTool::Uv, BuildTool::Poetry, BuildTool::Pip] {
            let inventory = read(tool, &[("pyproject.toml", "[project]\nname = \"x\"\n")]).unwrap();
            assert_eq!((inventory.modules.len(), inventory.entry_count()), (1, 0));
        }
    }

    #[test]
    fn broken_lockfiles_and_pins_are_named() {
        assert_eq!(reason(BuildTool::Uv, &[MANIFEST, ("uv.lock", "[")]), "uv.lock|it is not valid TOML");
        assert_eq!(reason(BuildTool::Poetry, &[MANIFEST, ("poetry.lock", "[")]), "poetry.lock|it is not valid TOML");
        assert_eq!(reason(BuildTool::Pip, &[("requirements.txt", "a>=1\n")]), "requirements.txt|requirements.txt line 1: 'a>=1' is not an exact version (use name==version)");
        assert!(reason(BuildTool::Pip, &[("pyproject.toml", "[")]).starts_with("pyproject.toml|pyproject.toml is not valid TOML: "));
    }

    #[test]
    fn a_declared_package_missing_from_the_lockfile_is_an_error() {
        let lock = "version = 1\n[[package]]\nname = \"other\"\nversion = \"1\"\nsource = { registry = \"x\" }\n";
        assert_eq!(reason(BuildTool::Uv, &[MANIFEST, ("uv.lock", lock)]), "uv.lock|the lockfile has no entry for a declared in pyproject.toml");
    }

    #[test]
    fn requirements_in_the_requirements_folder_are_read() {
        let dir = std::env::temp_dir().join(format!("ward-py-folder-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(dir.join("requirements")).unwrap();
        fs::write(dir.join("requirements/test.txt"), "t==1\n").unwrap();
        fs::write(dir.join("requirements/notes.md"), "x").unwrap();
        let inventory = PythonDependencySource.read(&Project::new(dir.clone(), BuildTool::Pip, false)).unwrap();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        let entry = &inventory.modules[0].dependencies[0];
        assert_eq!((entry.id.name.as_str(), entry.scope.name(), entry.source.as_str()), ("t", "test", "requirements/test.txt"));
    }

    #[test]
    fn a_lockfile_in_a_folder_above_the_project_is_read_up_to_the_repository_root() {
        let repo = std::env::temp_dir().join(format!("ward-pywalk-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&repo));
        fs::create_dir_all(repo.join("app")).unwrap();
        fs::write(repo.join("app/pyproject.toml"), "[project]\nname = \"x\"\ndependencies = [\"requests\"]\n").unwrap();
        fs::write(repo.join("uv.lock"), "[").unwrap();
        let mut project = Project::new(repo.join("app"), BuildTool::Uv, false);
        project.repository_root = repo.join("app");
        assert!(PythonDependencySource.read(&project).unwrap_err().reason.contains("no lockfile"));
        project.repository_root = repo.clone();
        let error = PythonDependencySource.read(&project).unwrap_err();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&repo));
        assert_eq!((error.subject.as_str(), error.reason.as_str()), ("../uv.lock", "it is not valid TOML"));
    }
}
