//! The layout of a Swift project from the text of its package manifest and Xcode projects, as
//! `SwiftLayouts` reads them.
mod manifest;
mod plist;
mod xcode;

use std::collections::BTreeMap;

/// The file that declares the targets and products of a package.
pub const MANIFEST: &str = "Package.swift";
/// The file of an Xcode project that declares its targets.
pub const PROJECT_FILE: &str = "project.pbxproj";
/// The names of the files the layout reads, for the type facts' project files.
pub const LAYOUT_FILES: [&str; 2] = [MANIFEST, PROJECT_FILE];
const GENERATED_FOLDERS: [&str; 5] = [".build", ".ward", "DerivedData", "Pods", "Carthage"];

/// The module of a file no target owns.
pub const IMPLICIT_MODULE: &str = "(implicit)";

/// A target of a package manifest or an Xcode project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwiftTarget {
    /// The target's name, which is its module name.
    pub name: String,
    /// The directories whose files it owns, relative to the project root.
    pub directories: Vec<String>,
    /// The files it lists, relative to the project root.
    pub files: Vec<String>,
    /// The names of the targets it depends on.
    pub dependencies: Vec<String>,
}

/// The targets of a project.
#[derive(Debug, Clone, Default)]
pub struct SwiftProjectLayout {
    targets: Vec<SwiftTarget>,
}

impl SwiftProjectLayout {
    /// The layout of `targets`.
    #[must_use]
    pub const fn new(targets: Vec<SwiftTarget>) -> Self {
        Self { targets }
    }

    /// The module of the file at `path`.
    #[must_use]
    pub fn module_of(&self, path: &str) -> String {
        self.targets
            .iter()
            .find(|target| target.files.iter().any(|file| file == path))
            .map_or_else(|| self.by_directory(path), |target| target.name.clone())
    }

    /// Whether a target is named `module`.
    #[must_use]
    pub fn declares(&self, module: &str) -> bool {
        self.targets.iter().any(|target| target.name == module)
    }

    fn by_directory(&self, path: &str) -> String {
        let mut owner = IMPLICIT_MODULE;
        let mut deepest = None;
        for target in &self.targets {
            for directory in &target.directories {
                let inside = path.strip_prefix(directory.as_str()).is_some_and(|rest| rest.starts_with('/'));
                if inside && deepest.is_none_or(|depth| directory.len() > depth) {
                    owner = &target.name;
                    deepest = Some(directory.len());
                }
            }
        }
        owner.to_owned()
    }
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

/// The directories of the targets whose `public` is the interface of a library product of the
/// package manifest, or `*` alone when the manifest does not name them literally. They are folders
/// and not target names, since an Xcode project may give the same files to targets of other names.
#[must_use]
pub fn library_directories(manifest: &str) -> Vec<String> {
    let libraries = manifest::library_targets(manifest);
    if libraries.is_empty() {
        return Vec::new();
    }
    let targets = manifest::read(manifest).unwrap_or_default();
    let directories_of = |name: &String| targets.iter().find(|target| &target.name == name).map(|target| target.directories.clone());
    let found: Option<Vec<Vec<String>>> = libraries.iter().map(directories_of).collect();
    found.map_or_else(|| vec!["*".to_owned()], |directories| directories.concat())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_directories_are_those_of_the_listed_targets_or_all_when_one_is_unknown() {
        let manifest = r#"let package = Package(name: "P", products: [.library(name: "K", targets: ["Kit"])],
            targets: [.target(name: "Kit", path: "Source"), .target(name: "Other")])"#;
        assert_eq!(library_directories(manifest), ["Source"]);
        assert_eq!(library_directories(&manifest.replace(r#"["Kit"]"#, r#"["Gone"]"#)), ["*"]);
        assert!(library_directories("let package = Package(name: \"P\")").is_empty());
    }
}
