//! What the symbol checks share: the project files of the language joined with the resolver of their
//! imports, and the named imports that resolve to a file of the project.

use crate::domain::dependency::ModuleResolver;
use super::facts::FileFacts;
use crate::domain::project::imports::ImportedName;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::rule::ProjectFiles;

const NAMESPACE: &str = "*";
const DEFAULT: &str = "default";

/// The files of the project and the resolver of the specifiers they write.
pub(in crate::domain::checks) struct Project<'t> {
    pub(in crate::domain::checks) files: &'t BTreeMap<String, FileFacts>,
    resolver: ModuleResolver,
}

/// A named import that resolves to a file of the project.
pub(in crate::domain::checks) struct NamedImport<'t> {
    /// The import.
    pub name: ImportedName,
    /// The project file it names.
    pub target: &'t str,
}

impl<'t> Project<'t> {
    pub(in crate::domain::checks) fn new(files: &'t BTreeMap<String, FileFacts>, manifests: &ProjectFiles) -> Self {
        let mut known: BTreeSet<String> = files.keys().cloned().collect();
        known.extend(manifests.existing_paths().into_iter().map(str::to_owned));
        Self { files, resolver: ModuleResolver::of_project(known, manifests) }
    }

    /// The parsed file that `specifier`, written in `from`, names.
    pub(in crate::domain::checks) fn target(&self, from: &str, specifier: &str) -> Option<&'t str> {
        let path = self.resolver.resolve(from, specifier)?;
        self.files.get_key_value(&path).map(|(key, _)| key.as_str())
    }

    /// The imports of `from` of a named member (neither the default nor the namespace) that
    /// resolve to a file other than `from`.
    pub fn named_imports(&self, from: &'t str) -> Vec<NamedImport<'t>> {
        self.files[from]
            .imports
            .iter()
            .filter(|name| name.member != NAMESPACE && name.member != DEFAULT)
            .filter_map(|name| {
                let target = self.target(from, &name.specifier).filter(|target| *target != from)?;
                Some(NamedImport { name: name.clone(), target })
            })
            .collect()
    }
}
