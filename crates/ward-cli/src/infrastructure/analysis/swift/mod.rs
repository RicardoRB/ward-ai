//! The dependency analysis of Swift files: each file belongs to the module of the package or Xcode
//! target that owns it, as `SwiftLayouts` and `SwiftDependencyAdapters` read the project.
mod manifest;
mod plist;
mod xcode;

use crate::application::analysis::DependencyAdapters;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use ward_lang_swift::domain::dependency::{SwiftModuleResolver, SwiftProjectLayout, SwiftTarget};
use ward_lang_swift::domain::summary::SwiftFileSummarizer;

const MANIFEST: &str = "Package.swift";
const GENERATED_FOLDERS: [&str; 5] = [".build", ".ward", "DerivedData", "Pods", "Carthage"];

/// The Swift dependency support of a project with a package manifest or an Xcode project.
pub struct SwiftDependencyAdapters;

impl DependencyAdapters for SwiftDependencyAdapters {
    fn for_project(&self, root: &Path, units: &[SourceUnit]) -> Vec<DependencySupport> {
        if units.iter().all(|unit| unit.language() != AnalysisLanguage::Swift) || !is_swift_project(root) {
            return Vec::new();
        }
        vec![DependencySupport {
            language: AnalysisLanguage::Swift,
            summarizer: Arc::new(SwiftFileSummarizer),
            resolver: Arc::new(SwiftModuleResolver::new(read_layout(root))),
        }]
    }
}

fn is_swift_project(root: &Path) -> bool {
    root.join(MANIFEST).is_file() || !xcode_projects(root).is_empty()
}

/// The targets of the package manifest and of every Xcode project at `root`.
fn read_layout(root: &Path) -> SwiftProjectLayout {
    let mut targets = package_targets(root);
    for project in xcode_projects(root) {
        targets.extend(xcode_targets(&project));
    }
    SwiftProjectLayout::new(targets.into_iter().map(ownable).collect())
}

/// A target without the generated folders, whose files are no module's.
fn ownable(mut target: SwiftTarget) -> SwiftTarget {
    target.directories.retain(|directory| !directory.split('/').any(|part| GENERATED_FOLDERS.contains(&part)));
    target
}

fn package_targets(root: &Path) -> Vec<SwiftTarget> {
    let manifest = root.join(MANIFEST);
    if !manifest.is_file() {
        return Vec::new();
    }
    let Ok(text) = fs::read_to_string(&manifest) else {
        log::warn!("event=swift-layout outcome=unreadable-manifest");
        return Vec::new();
    };
    manifest::read(&text).unwrap_or_else(|| {
        log::warn!("event=swift-layout outcome=computed-manifest");
        Vec::new()
    })
}

fn xcode_targets(project: &Path) -> Vec<SwiftTarget> {
    match fs::read_to_string(project).map_err(|error| error.to_string()).and_then(|text| xcode::read(&text)) {
        Ok(targets) => targets,
        Err(_) => {
            log::warn!("event=swift-layout outcome=unreadable-xcode-project");
            Vec::new()
        }
    }
}

fn xcode_projects(root: &Path) -> Vec<PathBuf> {
    let Ok(children) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut projects: Vec<PathBuf> = children
        .filter_map(Result::ok)
        .map(|child| child.path())
        .filter(|child| child.to_string_lossy().ends_with(".xcodeproj"))
        .map(|child| child.join("project.pbxproj"))
        .filter(|file| file.is_file())
        .collect();
    projects.sort();
    projects
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::port::DependencyResolver;

    #[test]
    fn a_package_gives_the_module_of_each_file_and_a_loose_folder_gives_no_support() {
        let dir = std::env::temp_dir().join(format!("ward-swift-layout-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("dir");
        let unit = SourceUnit::new("Sources/Core/A.swift", AnalysisLanguage::Swift, "struct A {}").expect("unit");
        assert!(SwiftDependencyAdapters.for_project(dir.as_path(), std::slice::from_ref(&unit)).is_empty());
        fs::write(
            dir.as_path().join(MANIFEST),
            "let package = Package(name: \"P\", targets: [.target(name: \"Core\"), .target(name: \"Gen\", path: \".build/x\")])",
        )
        .expect("manifest");
        let supports = SwiftDependencyAdapters.for_project(dir.as_path(), &[unit]);
        assert_eq!(supports.len(), 1);
        let resolver: &dyn DependencyResolver = supports[0].resolver.as_ref();
        assert_eq!(resolver.module_of("Sources/Core/A.swift").as_deref(), Some("Core"));
        assert_eq!(resolver.module_of(".build/x/B.swift"), None);
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
