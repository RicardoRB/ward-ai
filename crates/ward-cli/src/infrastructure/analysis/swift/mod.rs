//! The dependency analysis of Swift files: each file belongs to the module of the package or Xcode
//! target that owns it, as `SwiftLayouts` and `SwiftDependencyAdapters` read the project.
mod manifest;
mod plist;
mod xcode;

use crate::application::analysis::DependencyAdapters;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use ward_lang_swift::domain::dependency::{SwiftModuleResolver, SwiftProjectLayout, SwiftTarget};
use ward_lang_swift::domain::summary::SwiftFileSummarizer;

const MANIFEST: &str = "Package.swift";
const PROJECT_FILE: &str = "project.pbxproj";
const GENERATED_FOLDERS: [&str; 5] = [".build", ".ward", "DerivedData", "Pods", "Carthage"];

/// The Swift dependency support of a project with a package manifest or an Xcode project.
pub struct SwiftDependencyAdapters;

impl DependencyAdapters for SwiftDependencyAdapters {
    fn configuration_files(&self) -> &'static [&'static str] {
        &LAYOUT_FILES
    }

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

/// The names of the files the layout reads, for the type facts' project files.
pub const LAYOUT_FILES: [&str; 2] = [MANIFEST, PROJECT_FILE];

/// The targets of the package manifest and of every Xcode project at `root`.
fn read_layout(root: &Path) -> SwiftProjectLayout {
    let mut files = BTreeMap::new();
    if let Ok(text) = fs::read_to_string(root.join(MANIFEST)) {
        files.insert(MANIFEST.to_owned(), text);
    }
    for project in xcode_projects(root) {
        if let Ok(text) = fs::read_to_string(&project) {
            let relative = project.strip_prefix(root).unwrap_or(&project).to_string_lossy().replace('\\', "/");
            files.insert(relative, text);
        }
    }
    layout_of(&files)
}

/// The layout of a project from its files by path: the root `Package.swift` and the
/// `project.pbxproj` of each Xcode project at the root, in path order.
#[must_use]
pub fn layout_of(files: &BTreeMap<String, String>) -> SwiftProjectLayout {
    let mut targets = files.get(MANIFEST).map(|text| package_targets(text)).unwrap_or_default();
    for (path, text) in files {
        let at_root = path.strip_suffix(&format!("/{PROJECT_FILE}")).is_some_and(|bundle| bundle.ends_with(".xcodeproj") && !bundle.contains('/'));
        if at_root {
            targets.extend(xcode_targets(text));
        }
    }
    SwiftProjectLayout::new(targets.into_iter().map(ownable).collect())
}

/// A target without the generated folders, whose files are no module's.
fn ownable(mut target: SwiftTarget) -> SwiftTarget {
    target.directories.retain(|directory| !directory.split('/').any(|part| GENERATED_FOLDERS.contains(&part)));
    target
}

fn package_targets(text: &str) -> Vec<SwiftTarget> {
    manifest::read(text).unwrap_or_else(|| {
        log::warn!("event=swift-layout outcome=computed-manifest");
        Vec::new()
    })
}

fn xcode_targets(text: &str) -> Vec<SwiftTarget> {
    xcode::read(text).unwrap_or_else(|_| {
        log::warn!("event=swift-layout outcome=unreadable-xcode-project");
        Vec::new()
    })
}

fn xcode_projects(root: &Path) -> Vec<PathBuf> {
    let Ok(children) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut projects: Vec<PathBuf> = children
        .filter_map(Result::ok)
        .map(|child| child.path())
        .filter(|child| child.to_string_lossy().ends_with(".xcodeproj"))
        .map(|child| child.join(PROJECT_FILE))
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
