//! The inventory of a pip project: every `requirements*.txt` pin of the root and of `requirements/`.

use super::manifest::PythonManifest;
use super::requirements::{self, Pin};
use super::{lock::pypi};
use crate::domain::dependency::{DependencyInventory, DependencyScope, InventoryError, ModuleDependencies, PackageId};
use crate::domain::module_builder::ModuleBuilder;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub fn read(root: &Path) -> Result<DependencyInventory, InventoryError> {
    let project = root.to_string_lossy().into_owned();
    let files = requirements_files(root, &project)?;
    if files.is_empty() {
        return no_requirements(root, &project);
    }
    let mut builder = ModuleBuilder::new("requirements.txt", false);
    let mut sources: HashMap<PackageId, String> = HashMap::new();
    for file in &files {
        read_file(root, file, &mut builder, &mut sources, &project)?;
    }
    let mut module = builder.build("").map_err(|reason| InventoryError::new(&project, "requirements.txt", &reason, "pin every requirement with `==`, for example with `pip-compile`"))?;
    for entry in &mut module.dependencies {
        if let Some(source) = sources.get(&entry.id) {
            entry.source.clone_from(source);
        }
        entry.configurations.clear();
        entry.line = 0;
    }
    log::debug!("event=dependency-source source=requirements files={} entries={}", files.len(), module.dependencies.len());
    Ok(DependencyInventory::new(vec![module]))
}

fn no_requirements(root: &Path, project: &str) -> Result<DependencyInventory, InventoryError> {
    if PythonManifest::read(root, root)?.declares_packages() {
        return Err(InventoryError::new(project, "requirements.txt", "the project declares dependencies and has no pinned requirements file", "run `pip freeze > requirements.txt` or `pip-compile`"));
    }
    Ok(DependencyInventory::new(vec![ModuleDependencies::new("", Vec::new())]))
}

fn read_file(root: &Path, file: &Path, builder: &mut ModuleBuilder, sources: &mut HashMap<PackageId, String>, project: &str) -> Result<(), InventoryError> {
    let name = file_name(file);
    let scope = scope_of(&name);
    let pins = requirements::read(root, file).map_err(|reason| InventoryError::new(project, &super::manifest::relative(root, file), &reason, "pin every requirement with `==`, for example with `pip-compile`"))?;
    for pin in &pins {
        add(builder, sources, pin, scope);
    }
    Ok(())
}

fn add(builder: &mut ModuleBuilder, sources: &mut HashMap<PackageId, String>, pin: &Pin, scope: DependencyScope) {
    let id = pypi(&pin.name, &pin.version);
    builder.add(&id, true).scope(&id, scope);
    if !pin.transitive {
        builder.direct(&id, scope, &pin.file);
    }
    sources.entry(id).and_modify(|own| *own = (*own).clone().min(pin.file.clone())).or_insert_with(|| pin.file.clone());
}

fn scope_of(file: &str) -> DependencyScope {
    if file.contains("dev") {
        DependencyScope::Development
    } else if file.contains("test") {
        DependencyScope::Test
    } else {
        DependencyScope::Runtime
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn is_requirements_file(name: &str) -> bool {
    name.starts_with("requirements") && name.ends_with(".txt")
}

fn requirements_files(root: &Path, project: &str) -> Result<Vec<PathBuf>, InventoryError> {
    let mut files = Vec::new();
    for dir in [root.to_path_buf(), root.join("requirements")] {
        if !dir.is_dir() {
            continue;
        }
        let listed = std::fs::read_dir(&dir).map_err(|_| InventoryError::new(project, "requirements", "the folder cannot be read", "check its permissions"))?;
        let mut found: Vec<PathBuf> = listed
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .filter(|path| is_requirements_file(&file_name(path)) || (dir != root && file_name(path).ends_with(".txt")))
            .collect();
        found.sort_by_key(|path| file_name(path));
        files.extend(found);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_name_decides_the_scope() {
        assert_eq!(scope_of("requirements-dev.txt"), DependencyScope::Development);
        assert_eq!(scope_of("requirements-test.txt"), DependencyScope::Test);
        assert_eq!(scope_of("requirements.txt"), DependencyScope::Runtime);
        assert!(is_requirements_file("requirements-x.txt") && !is_requirements_file("base.txt"));
    }
}
