//! The modules of a Swift project and the edges between its files, as `SwiftProjectLayout`,
//! `SwiftTarget` and `SwiftModuleResolver` find them: a file belongs to the target that lists it,
//! else to the target whose directory holds it most closely, else to the implicit module.
use crate::domain::summary::{MODULE_PREFIX, NAME_PREFIX, last_component};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{DependencyEdge, FileSummary, Reference};
use ward_analysis_api::domain::port::DependencyResolver;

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

/// Links a file to the files of the modules it imports, and to the files of its own module that
/// declare a type it names.
pub struct SwiftModuleResolver {
    layout: SwiftProjectLayout,
}

impl SwiftModuleResolver {
    /// The resolver over `layout`.
    #[must_use]
    pub const fn new(layout: SwiftProjectLayout) -> Self {
        Self { layout }
    }
}

type Index = BTreeMap<String, BTreeMap<String, Vec<String>>>;

impl DependencyResolver for SwiftModuleResolver {
    fn resolve(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        let mut files_by_module: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut types_by_module: Index = BTreeMap::new();
        for summary in summaries {
            let module = self.layout.module_of(&summary.path);
            files_by_module.entry(module.clone()).or_default().push(summary.path.clone());
            let types = types_by_module.entry(module).or_default();
            for symbol in &summary.declared {
                types.entry(last_component(&symbol.name).to_owned()).or_default().push(summary.path.clone());
            }
        }
        let mut edges = Vec::new();
        for summary in summaries {
            for reference in &summary.imports {
                let targets = if let Some(name) = reference.specifier.strip_prefix(NAME_PREFIX) {
                    types_by_module.get(&self.layout.module_of(&summary.path)).and_then(|types| types.get(name))
                } else {
                    reference
                        .specifier
                        .strip_prefix(MODULE_PREFIX)
                        .filter(|module| !module.is_empty() && self.layout.declares(module))
                        .and_then(|module| files_by_module.get(module))
                };
                add_edges(&summary.path, reference, targets, &mut edges);
            }
        }
        edges
    }

    fn module_of(&self, path: &str) -> Option<String> {
        let module = self.layout.module_of(path);
        (module != IMPLICIT_MODULE).then_some(module)
    }
}

fn add_edges(from: &str, reference: &Reference, targets: Option<&Vec<String>>, edges: &mut Vec<DependencyEdge>) {
    for to in targets.into_iter().flatten().filter(|to| *to != from) {
        edges.push(DependencyEdge { from: from.to_owned(), to: to.clone(), reference: reference.clone() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(name: &str, directories: &[&str], files: &[&str]) -> SwiftTarget {
        SwiftTarget {
            name: name.to_owned(),
            directories: directories.iter().map(|d| (*d).to_owned()).collect(),
            files: files.iter().map(|f| (*f).to_owned()).collect(),
            dependencies: Vec::new(),
        }
    }

    #[test]
    fn a_listed_file_wins_then_the_deepest_directory_then_the_implicit_module() {
        let layout = SwiftProjectLayout::new(vec![
            target("App", &["Sources"], &["Other/Main.swift"]),
            target("Core", &["Sources/Core"], &[]),
        ]);
        assert_eq!(layout.module_of("Other/Main.swift"), "App");
        assert_eq!(layout.module_of("Sources/Core/A.swift"), "Core");
        assert_eq!(layout.module_of("Sources/B.swift"), "App");
        assert_eq!(layout.module_of("SourcesX/C.swift"), IMPLICIT_MODULE);
        let resolver = SwiftModuleResolver::new(layout);
        assert_eq!(resolver.module_of("Loose.swift"), None);
        assert_eq!(resolver.module_of("Sources/Core/A.swift").as_deref(), Some("Core"));
    }
}
