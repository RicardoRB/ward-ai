//! The .NET inventory of a project: one module per `.csproj` with a lockfile or assets file.

use super::nuget::{self, Entry};
use super::projects::project_files;
use crate::domain::dependency::{DependencyInventory, DependencyScope, DependencySource, InventoryError, ModuleDependencies};
use crate::domain::module_builder::ModuleBuilder;
use crate::domain::path::normalized;
use crate::domain::project::Project;
use std::path::Path;

const LOCK: &str = "packages.lock.json";
const ASSETS: &str = "obj/project.assets.json";
const RESTORE: &str = "run `dotnet restore --use-lock-file`";

#[derive(Default)]
pub struct DotnetDependencySource;

impl DependencySource for DotnetDependencySource {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        let root = normalized(&std::path::absolute(&project.root).unwrap_or_else(|_| project.root.clone()));
        let mut modules = Vec::new();
        for file in project_files(&project.root) {
            modules.extend(module(&root, &file)?);
        }
        if modules.is_empty() {
            modules.push(ModuleDependencies::new("", Vec::new()));
        }
        log::debug!("event=dependency-source source=dotnet modules={}", modules.len());
        Ok(DependencyInventory::new(modules))
    }
}

fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root).map(|rest| rest.to_string_lossy().replace('\\', "/")).unwrap_or_default()
}

fn read(root: &Path, file: &Path, label: &str) -> Result<String, InventoryError> {
    std::fs::read_to_string(file).map_err(|_| InventoryError::new(&root.to_string_lossy(), label, "it cannot be read", "check its permissions"))
}

fn module(root: &Path, project_file: &Path) -> Result<Option<ModuleDependencies>, InventoryError> {
    let directory = project_file.parent().unwrap_or(root);
    let declared_in = relative(root, project_file);
    let text = read(root, project_file, &declared_in)?;
    let Some(lock_name) = [LOCK, ASSETS].into_iter().find(|name| directory.join(name).is_file()) else {
        if text.contains("<PackageReference") {
            return Err(InventoryError::new(&root.to_string_lossy(), &declared_in, "the project declares packages and has no packages.lock.json or project.assets.json", RESTORE));
        }
        return Ok(None);
    };
    let lock = directory.join(lock_name);
    let label = relative(root, &lock);
    let scope = if text.contains("<IsTestProject>true") || text.contains("Microsoft.NET.Test.Sdk") { DependencyScope::Test } else { DependencyScope::Runtime };
    let mut builder = ModuleBuilder::new(&label, false);
    for entry in entries(root, &lock, &label, lock_name == ASSETS)? {
        builder.add(&entry.id, true).scope(&entry.id, scope);
        for child in &entry.requires {
            builder.edge(&entry.id, child);
        }
        if entry.direct {
            builder.direct(&entry.id, scope, &declared_in);
        }
    }
    let module = builder.build(&relative(root, directory)).map_err(|reason| InventoryError::new(&root.to_string_lossy(), &label, &reason, RESTORE))?;
    Ok(Some(module))
}

fn entries(root: &Path, lock: &Path, label: &str, assets: bool) -> Result<Vec<Entry>, InventoryError> {
    let text = read(root, lock, label)?;
    let read = if assets { nuget::assets(&text) } else { nuget::lock(&text) };
    read.map_err(|reason| InventoryError::new(&root.to_string_lossy(), label, &reason, RESTORE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::BuildTool;
    use std::fs;

    fn read_project(files: &[(&str, &str)]) -> Result<DependencyInventory, InventoryError> {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-dotnet-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        for (name, content) in files {
            fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            fs::write(root.join(name), content).unwrap();
        }
        let result = DotnetDependencySource.read(&Project { root: root.clone(), build_tool: BuildTool::Dotnet, wrapper: false });
        let _ = fs::remove_dir_all(&root);
        result
    }

    const PROJECT: (&str, &str) = ("App.csproj", "<Project><ItemGroup><PackageReference Include=\"A\" /></ItemGroup></Project>");

    #[test]
    fn a_project_with_packages_needs_a_restore() {
        let error = read_project(&[PROJECT]).unwrap_err();
        assert_eq!((error.subject.as_str(), error.fix.as_str()), ("App.csproj", RESTORE));
    }

    #[test]
    fn a_project_without_packages_has_an_empty_module_and_a_broken_lock_is_named() {
        assert_eq!(read_project(&[("App.csproj", "<Project/>")]).unwrap().entry_count(), 0);
        let error = read_project(&[PROJECT, (LOCK, "{")]).unwrap_err();
        assert_eq!((error.subject.as_str(), error.reason.as_str()), (LOCK, "it is not valid JSON"));
    }

    #[test]
    fn a_test_project_has_test_scope() {
        let lock = r#"{"version":1,"dependencies":{"net8.0":{"A":{"type":"Direct","resolved":"1.0.0"}}}}"#;
        let project = ("App.csproj", "<Project><PackageReference Include=\"Microsoft.NET.Test.Sdk\" /></Project>");
        let inventory = read_project(&[project, (LOCK, lock)]).unwrap();
        assert_eq!(inventory.modules[0].dependencies[0].scope, DependencyScope::Test);
    }
}
