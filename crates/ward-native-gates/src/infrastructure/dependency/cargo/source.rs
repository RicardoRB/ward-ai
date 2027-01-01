//! The Cargo inventory of a project from `Cargo.lock` and the manifests of its workspace.

use super::lock::{read, CargoLockfile};
use crate::infrastructure::dependency::lock_files::{relative as lock_relative, root_with};
use super::manifest::{members, CargoManifest};
use crate::domain::dependency::{DependencyInventory, DependencySource, InventoryError, ModuleDependencies, PackageId};
use crate::domain::module_builder::ModuleBuilder;
use crate::domain::project::Project;
use std::collections::{HashSet, VecDeque};
use std::path::Path;

const LOCK: &str = "Cargo.lock";
const FIX: &str = "cargo generate-lockfile";

#[derive(Default)]
pub struct CargoDependencySource;

impl DependencySource for CargoDependencySource {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        let root = &project.root;
        let mut manifests = vec![CargoManifest::read(root, root)?];
        for dir in members(root) {
            manifests.push(CargoManifest::read(root, &dir)?);
        }
        let project_name = root.to_string_lossy();
        let lock_file = root_with(project, &[LOCK]).join(LOCK);
        let inventory = if lock_file.is_file() {
            locked(&project_name, &lock_file, &lock_relative(root, &lock_file), &manifests)?
        } else if manifests.iter().any(|member| !member.declared.is_empty()) {
            return Err(InventoryError::new(&project_name, LOCK, "the project declares dependencies and has no lockfile", &format!("run `{FIX}`")));
        } else {
            DependencyInventory::new(manifests.iter().map(|member| ModuleDependencies::new(&member.path, Vec::new())).collect())
        };
        log::debug!("event=dependency-source tool=cargo modules={} entries={}", inventory.modules.len(), inventory.entry_count());
        Ok(inventory)
    }
}

fn locked(project: &str, file: &Path, label: &str, manifests: &[CargoManifest]) -> Result<DependencyInventory, InventoryError> {
    let text = std::fs::read_to_string(file).map_err(|_| InventoryError::new(project, label, "it cannot be read", "check the file's permissions"))?;
    let lock = read(&text).map_err(|reason| InventoryError::new(project, label, &reason, &format!("run `{FIX}` with a supported version")))?;
    let modules: Result<Vec<ModuleDependencies>, InventoryError> = manifests.iter().map(|member| module(project, &lock, label, member)).collect();
    Ok(DependencyInventory::new(modules?))
}

fn module(project: &str, lock: &CargoLockfile, label: &str, member: &CargoManifest) -> Result<ModuleDependencies, InventoryError> {
    let mut builder = ModuleBuilder::new(label, true);
    let mut seeds = Vec::new();
    for (name, scope) in &member.declared {
        let Some(ids) = lock.by_name.get(name) else {
            if lock.local.contains(name) {
                continue;
            }
            let reason = format!("the lockfile has no entry for {name} declared in {}", member.manifest);
            return Err(InventoryError::new(project, label, &reason, &format!("run `{FIX}`")));
        };
        for id in ids {
            builder.direct(id, *scope, &member.manifest);
            seeds.push(id.clone());
        }
    }
    reach(&mut builder, lock, seeds);
    builder.build(&member.path).map_err(|reason| InventoryError::new(project, label, &reason, &format!("run `{FIX}`")))
}

fn reach(builder: &mut ModuleBuilder, lock: &CargoLockfile, seeds: Vec<PackageId>) {
    let mut work: VecDeque<PackageId> = seeds.into();
    let mut seen = HashSet::new();
    while let Some(id) = work.pop_front() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(locked) = lock.packages.get(&id) else { continue };
        builder.add(&id, locked.released);
        for child in &locked.requires {
            builder.edge(&id, child);
            work.push_back(child.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::BuildTool;
    use std::fs;

    fn read_project(files: &[(&str, &str)]) -> Result<DependencyInventory, InventoryError> {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-cargosrc-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(&root).unwrap();
        for (name, content) in files {
            fs::write(root.join(name), content).unwrap();
        }
        let result = CargoDependencySource.read(&Project::new(root.clone(), BuildTool::Cargo, false));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        result
    }

    const MANIFEST: (&str, &str) = ("Cargo.toml", "[package]\nname = \"x\"\n[dependencies]\nserde = \"1\"\n");

    fn reason(files: &[(&str, &str)]) -> String {
        let error = read_project(files).unwrap_err();
        format!("{}|{}", error.subject, error.reason)
    }

    #[test]
    fn a_project_with_dependencies_needs_a_lockfile() {
        assert_eq!(reason(&[MANIFEST]), "Cargo.lock|the project declares dependencies and has no lockfile");
    }

    #[test]
    fn a_project_without_dependencies_has_an_empty_module() {
        let inventory = read_project(&[("Cargo.toml", "[package]\nname = \"x\"\n")]).unwrap();
        assert_eq!((inventory.modules.len(), inventory.entry_count()), (1, 0));
    }

    #[test]
    fn a_broken_lockfile_or_a_missing_entry_is_named() {
        assert_eq!(reason(&[MANIFEST, ("Cargo.lock", "[")]), "Cargo.lock|it is not valid TOML");
        let lock = "[[package]]\nname = \"other\"\nversion = \"1\"\nsource = \"registry+x\"\n";
        assert_eq!(reason(&[MANIFEST, ("Cargo.lock", lock)]), "Cargo.lock|the lockfile has no entry for serde declared in Cargo.toml");
    }

    #[test]
    fn a_dependency_on_a_local_crate_is_not_an_entry() {
        let manifest = ("Cargo.toml", "[package]\nname = \"x\"\n[dependencies]\nsibling = { path = \"../s\" }\n");
        let lock = "[[package]]\nname = \"sibling\"\nversion = \"0.1.0\"\n";
        let inventory = read_project(&[manifest, ("Cargo.lock", lock)]).unwrap();
        assert_eq!(inventory.entry_count(), 0);
    }

    #[test]
    fn a_lockfile_in_a_folder_above_the_project_is_read_up_to_the_repository_root() {
        let repo = std::env::temp_dir().join(format!("ward-cargowalk-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&repo));
        fs::create_dir_all(repo.join("crate")).unwrap();
        fs::write(repo.join("crate/Cargo.toml"), MANIFEST.1).unwrap();
        fs::write(repo.join("Cargo.lock"), "[").unwrap();
        let mut project = Project::new(repo.join("crate"), BuildTool::Cargo, false);
        assert!(CargoDependencySource.read(&project).unwrap_err().reason.contains("no lockfile"));
        project.repository_root = repo.clone();
        let error = CargoDependencySource.read(&project).unwrap_err();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&repo));
        assert_eq!((error.subject.as_str(), error.reason.as_str()), ("../Cargo.lock", "it is not valid TOML"));
    }
}
