//! The Cargo inventory of a project from `Cargo.lock` and the manifests of its workspace.

use super::lock::{read, CargoLockfile};
use crate::infrastructure::dependency::lock_files::{relative as lock_relative, root_with};
use super::manifest::{members, CargoManifest};
use crate::domain::dependency::{DependencyInventory, DependencyScope, DependencySource, InventoryError, ModuleDependencies, PackageId};
use crate::domain::module_builder::ModuleBuilder;
use crate::domain::project::Project;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

const LOCK: &str = "Cargo.lock";
const FIX: &str = "cargo generate-lockfile";

/// Reads `Cargo.lock`. A proc-macro crate and what only it needs run at build time and are not in
/// the binary, so they get the development scope; Ward finds them in the unpacked registry copy of
/// the crate, as cargo never runs.
pub struct CargoDependencySource {
    cargo_home: PathBuf,
}

impl Default for CargoDependencySource {
    /// `CARGO_HOME`, else `~/.cargo`.
    fn default() -> CargoDependencySource {
        let configured = std::env::var_os("CARGO_HOME").filter(|folder| !folder.is_empty()).map(PathBuf::from);
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        CargoDependencySource { cargo_home: configured.unwrap_or_else(|| home.join(".cargo")) }
    }
}

impl CargoDependencySource {
    pub fn with_cargo_home(cargo_home: PathBuf) -> CargoDependencySource {
        CargoDependencySource { cargo_home }
    }

    fn proc_macro(&self, id: &PackageId) -> bool {
        let Ok(indexes) = std::fs::read_dir(self.cargo_home.join("registry/src")) else { return false };
        indexes.flatten().any(|index| {
            let manifest = index.path().join(format!("{}-{}", id.name, id.version)).join("Cargo.toml");
            let table: Option<toml::Table> = std::fs::read_to_string(manifest).ok().and_then(|text| text.parse().ok());
            table.and_then(|table| table.get("lib")?.get("proc-macro")?.as_bool()).unwrap_or(false)
        })
    }
}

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
            self.locked(&project_name, &lock_file, &lock_relative(root, &lock_file), &manifests)?
        } else if manifests.iter().any(|member| !member.declared.is_empty()) {
            return Err(InventoryError::new(&project_name, LOCK, "the project declares dependencies and has no lockfile", &format!("run `{FIX}`")));
        } else {
            DependencyInventory::new(manifests.iter().map(|member| ModuleDependencies::new(&member.path, Vec::new())).collect())
        };
        log::debug!("event=dependency-source tool=cargo modules={} entries={}", inventory.modules.len(), inventory.entry_count());
        Ok(inventory)
    }
}

impl CargoDependencySource {
    fn locked(&self, project: &str, file: &Path, label: &str, manifests: &[CargoManifest]) -> Result<DependencyInventory, InventoryError> {
        let text = std::fs::read_to_string(file).map_err(|_| InventoryError::new(project, label, "it cannot be read", "check the file's permissions"))?;
        let lock = read(&text).map_err(|reason| InventoryError::new(project, label, &reason, &format!("run `{FIX}` with a supported version")))?;
        let modules: Result<Vec<ModuleDependencies>, InventoryError> = manifests.iter().map(|member| self.module(project, &lock, label, member)).collect();
        Ok(DependencyInventory::new(modules?))
    }

    fn module(&self, project: &str, lock: &CargoLockfile, label: &str, member: &CargoManifest) -> Result<ModuleDependencies, InventoryError> {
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
        self.reach(&mut builder, lock, seeds);
        builder.build(&member.path).map_err(|reason| InventoryError::new(project, label, &reason, &format!("run `{FIX}`")))
    }

    fn reach(&self, builder: &mut ModuleBuilder, lock: &CargoLockfile, seeds: Vec<PackageId>) {
        let mut work: VecDeque<PackageId> = seeds.into();
        let mut seen = HashSet::new();
        while let Some(id) = work.pop_front() {
            if !seen.insert(id.clone()) {
                continue;
            }
            let Some(locked) = lock.packages.get(&id) else { continue };
            builder.add(&id, locked.released);
            for child in &locked.requires {
                if self.proc_macro(child) {
                    builder.scope(child, DependencyScope::Development);
                } else {
                    builder.edge(&id, child);
                }
                work.push_back(child.clone());
            }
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
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        for (name, content) in files {
            fs::write(root.join(name), content).unwrap();
        }
        let result = CargoDependencySource::default().read(&Project::new(root.clone(), BuildTool::Cargo, false));
        let _ = fs::remove_dir_all(&root);
        result
    }

    const MANIFEST: (&str, &str) = ("Cargo.toml", "[package]\nname = \"x\"\n[dependencies]\nserde = \"1\"\n");

    fn reason(files: &[(&str, &str)]) -> String {
        let error = read_project(files).unwrap_err();
        format!("{}|{}", error.subject, error.reason)
    }

    #[test]
    fn a_proc_macro_crate_and_what_only_it_needs_are_not_runtime() {
        let cargo_home = std::env::temp_dir().join(format!("ward-cargohome-{}", std::process::id()));
        let _ = fs::remove_dir_all(&cargo_home);
        let unpacked = cargo_home.join("registry/src/index/derive-1.0.0");
        fs::create_dir_all(&unpacked).unwrap();
        fs::write(unpacked.join("Cargo.toml"), "[lib]\nproc-macro = true\n").unwrap();
        let manifest = ("Cargo.toml", "[package]\nname = \"x\"\n[dependencies]\nserde = \"1\"\n[build-dependencies]\ncc = \"1\"\n");
        let entry = |name: &str, version: &str, requires: &str| format!("[[package]]\nname = \"{name}\"\nversion = \"{version}\"\nsource = \"registry+x\"\ndependencies = [{requires}]\n");
        let lock = [entry("serde", "1.0.0", "\"derive\", \"keep\""), entry("derive", "1.0.0", "\"helper\", \"keep\""), entry("helper", "1.0.0", ""), entry("keep", "1.0.0", ""), entry("cc", "1.0.0", "")].concat();
        let root = std::env::temp_dir().join(format!("ward-cargoproc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("Cargo.toml"), manifest.1).unwrap();
        fs::write(root.join("Cargo.lock"), lock).unwrap();
        let inventory = CargoDependencySource::with_cargo_home(cargo_home.clone()).read(&Project::new(root.clone(), BuildTool::Cargo, false)).unwrap();
        let _ = (fs::remove_dir_all(&root), fs::remove_dir_all(&cargo_home));
        let scopes: Vec<String> = inventory.modules[0].dependencies.iter().map(|dependency| format!("{}:{}", dependency.id.name, dependency.scope.name())).collect();
        assert_eq!(scopes, ["cc:development", "derive:development", "helper:development", "keep:runtime", "serde:runtime"]);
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
        let _ = fs::remove_dir_all(&repo);
        fs::create_dir_all(repo.join("crate")).unwrap();
        fs::write(repo.join("crate/Cargo.toml"), MANIFEST.1).unwrap();
        fs::write(repo.join("Cargo.lock"), "[").unwrap();
        let mut project = Project::new(repo.join("crate"), BuildTool::Cargo, false);
        assert!(CargoDependencySource::default().read(&project).unwrap_err().reason.contains("no lockfile"));
        project.repository_root = repo.clone();
        let error = CargoDependencySource::default().read(&project).unwrap_err();
        let _ = fs::remove_dir_all(&repo);
        assert_eq!((error.subject.as_str(), error.reason.as_str()), ("../Cargo.lock", "it is not valid TOML"));
    }
}
