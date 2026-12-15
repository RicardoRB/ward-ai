//! The Swift inventory of a SwiftPM or Xcode project: every pin is a package, the ones the project
//! declares are direct.

use super::manifest::{package_swift, pbxproj};
use super::resolved::{self, Pin};
use crate::domain::dependency::{DependencyInventory, DependencyScope, DependencySource, InventoryError, ModuleDependencies, PackageId};
use crate::domain::module_builder::ModuleBuilder;
use crate::domain::project::{BuildTool, Project};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const RESOLVED: &str = "Package.resolved";
const PACKAGE_SWIFT: &str = "Package.swift";
const SHARED: &str = "xcshareddata/swiftpm/Package.resolved";

#[derive(Default)]
pub struct SwiftDependencySource;

struct Declared {
    locations: BTreeSet<String>,
    file: String,
}

impl DependencySource for SwiftDependencySource {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        let root = &project.root;
        let xcode = project.build_tool == BuildTool::Xcode;
        let declared = if xcode { declared_by_xcode(root)? } else { declared_by_swift_pm(root)? };
        let resolve_fix = if xcode { "run `xcodebuild -resolvePackageDependencies`" } else { "run `swift package resolve`" };
        let resolved = root.join(RESOLVED);
        let Some(file) = (if xcode { xcode_resolved(root) } else { resolved.is_file().then_some(resolved) }) else {
            if declared.locations.is_empty() {
                return Ok(DependencyInventory::new(vec![ModuleDependencies::new("", Vec::new())]));
            }
            return Err(InventoryError::new(&root.to_string_lossy(), RESOLVED, "the project declares packages and has no Package.resolved", resolve_fix));
        };
        let label = file.strip_prefix(root).map(|rest| rest.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        let project_name = root.to_string_lossy();
        let text = std::fs::read_to_string(&file).map_err(|_| InventoryError::new(&project_name, &label, "it cannot be read", "check its permissions"))?;
        let pins = resolved::read(&text).map_err(|reason| InventoryError::new(&project_name, &label, &reason, "run `swift package resolve`"))?;
        let mut builder = ModuleBuilder::new(&label, false);
        for pin in &pins {
            builder.add(&pin.id, pin.released).scope(&pin.id, DependencyScope::Runtime);
        }
        for location in &declared.locations {
            let reason = format!("Package.resolved has no pin for {location} declared in {}", declared.file);
            let id = pin_for(&pins, location).ok_or_else(|| InventoryError::new(&project_name, &label, &reason, resolve_fix))?;
            builder.direct(&id, DependencyScope::Runtime, &declared.file);
        }
        let module = builder.build("").map_err(|reason| InventoryError::new(&project_name, &label, &reason, resolve_fix))?;
        log::debug!("event=dependency-source source={label} modules=1 entries={}", module.dependencies.len());
        Ok(DependencyInventory::new(vec![module]))
    }
}

fn pin_for(pins: &[Pin], location: &str) -> Option<PackageId> {
    pins.iter().find(|pin| pin.id.name == location || pin.identity == location).map(|pin| pin.id.clone())
}

fn declared_by_swift_pm(root: &Path) -> Result<Declared, InventoryError> {
    let file = root.join(PACKAGE_SWIFT);
    let project = root.to_string_lossy();
    if !file.is_file() {
        return Ok(Declared { locations: BTreeSet::new(), file: PACKAGE_SWIFT.to_owned() });
    }
    let text = std::fs::read_to_string(&file).map_err(|_| InventoryError::new(&project, PACKAGE_SWIFT, "it cannot be read", "check its permissions"))?;
    let locations = package_swift(&text).map_err(|reason| InventoryError::new(&project, PACKAGE_SWIFT, &reason, "write each .package url as a string literal"))?;
    Ok(Declared { locations, file: PACKAGE_SWIFT.to_owned() })
}

fn declared_by_xcode(root: &Path) -> Result<Declared, InventoryError> {
    let mut locations = BTreeSet::new();
    let mut declaring = "project.pbxproj".to_owned();
    for project_dir in children(root, ".xcodeproj") {
        let file = project_dir.join("project.pbxproj");
        if !file.is_file() {
            continue;
        }
        declaring = file.strip_prefix(root).map(|rest| rest.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        let text = std::fs::read_to_string(&file).map_err(|_| InventoryError::new(&root.to_string_lossy(), &declaring, "it cannot be read", "check its permissions"))?;
        locations.extend(pbxproj(&text));
    }
    Ok(Declared { locations, file: declaring })
}

fn xcode_resolved(root: &Path) -> Option<PathBuf> {
    let workspaces = children(root, ".xcworkspace").into_iter().map(|dir| dir.join(SHARED));
    let projects = children(root, ".xcodeproj").into_iter().map(|dir| dir.join("project.xcworkspace").join(SHARED));
    workspaces.chain(projects).find(|file| file.is_file())
}

fn children(root: &Path, suffix: &str) -> Vec<PathBuf> {
    let Ok(listed) = std::fs::read_dir(root) else { return Vec::new() };
    let mut dirs: Vec<PathBuf> = listed.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_dir() && path.file_name().is_some_and(|name| name.to_string_lossy().ends_with(suffix))).collect();
    dirs.sort_by_key(|dir| dir.to_string_lossy().into_owned());
    dirs
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn read(tool: BuildTool, files: &[(&str, &str)]) -> Result<DependencyInventory, InventoryError> {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-swift-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        for (name, content) in files {
            fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            fs::write(root.join(name), content).unwrap();
        }
        let result = SwiftDependencySource.read(&Project::new(root.clone(), tool, false));
        let _ = fs::remove_dir_all(&root);
        result
    }

    const MANIFEST: (&str, &str) = (PACKAGE_SWIFT, ".package(url: \"https://github.com/a/b.git\", from: \"1\")");

    fn failure(tool: BuildTool, files: &[(&str, &str)]) -> String {
        let error = read(tool, files).unwrap_err();
        format!("{}|{}|{}", error.subject, error.reason, error.fix)
    }

    #[test]
    fn a_project_with_packages_needs_a_resolved_file() {
        assert_eq!(failure(BuildTool::SwiftPm, &[MANIFEST]), "Package.resolved|the project declares packages and has no Package.resolved|run `swift package resolve`");
        let pbx = ("A.xcodeproj/project.pbxproj", "repositoryURL = \"https://github.com/a/b\";");
        assert!(failure(BuildTool::Xcode, &[pbx]).ends_with("run `xcodebuild -resolvePackageDependencies`"));
    }

    #[test]
    fn a_project_without_packages_has_an_empty_module() {
        assert_eq!(read(BuildTool::SwiftPm, &[]).unwrap().entry_count(), 0);
        assert_eq!(read(BuildTool::Xcode, &[("A.xcodeproj/project.pbxproj", "")]).unwrap().entry_count(), 0);
    }

    #[test]
    fn a_pin_missing_for_a_declared_package_or_a_broken_file_is_named() {
        let other = ("Package.resolved", r#"{"version":2,"pins":[{"identity":"c","location":"https://github.com/c/d","state":{"version":"1"}}]}"#);
        assert_eq!(failure(BuildTool::SwiftPm, &[MANIFEST, other]), "Package.resolved|Package.resolved has no pin for github.com/a/b declared in Package.swift|run `swift package resolve`");
        assert_eq!(failure(BuildTool::SwiftPm, &[MANIFEST, ("Package.resolved", "{")]), "Package.resolved|it is not valid JSON|run `swift package resolve`");
        assert!(failure(BuildTool::SwiftPm, &[("Package.swift", ".package(url: x, from: \"1\")")]).contains("string literal"));
    }

    #[test]
    fn a_pin_is_found_by_its_identity_too() {
        let manifest = (PACKAGE_SWIFT, ".package(url: \"swift-log\", from: \"1\")");
        let resolved = ("Package.resolved", r#"{"version":2,"pins":[{"identity":"Swift-Log","location":"https://github.com/apple/swift-log","state":{"version":"1.0.0"}}]}"#);
        let inventory = read(BuildTool::SwiftPm, &[manifest, resolved]).unwrap();
        assert!(inventory.modules[0].dependencies[0].direct());
    }
}
