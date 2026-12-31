//! The dependency analysis of Swift files: each file belongs to the module of the package or Xcode
//! target that owns it, as `SwiftLayouts` and `SwiftDependencyAdapters` read the project.
use crate::application::analysis::DependencyAdapters;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use ward_lang_swift::domain::dependency::{SwiftModuleResolver, SwiftProjectLayout};
pub use ward_lang_swift::domain::layout::{LAYOUT_FILES, layout_of};
use ward_lang_swift::domain::layout::{MANIFEST, PROJECT_FILE};
use ward_lang_swift::domain::summary::SwiftFileSummarizer;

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
