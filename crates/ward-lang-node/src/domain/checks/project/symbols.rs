//! What the symbol checks share: the project files of the language joined with the resolver of their
//! imports, and the named imports that resolve to a file of the project.

use crate::domain::dependency::ModuleResolver;
use crate::domain::project::imports::{ImportedName, imported_names};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::rule::ProjectFiles;

const NAMESPACE: &str = "*";
const DEFAULT: &str = "default";

/// The parsed files of the project and the resolver of the specifiers they write.
pub(in crate::domain::checks) struct Project<'t> {
    pub(in crate::domain::checks) trees: &'t BTreeMap<String, SyntaxNode>,
    resolver: ModuleResolver,
}

/// A named import that resolves to a parsed file of the project.
pub(in crate::domain::checks) struct NamedImport<'t> {
    /// The import.
    pub name: ImportedName,
    /// The project file it names.
    pub target: &'t str,
}

impl<'t> Project<'t> {
    pub(in crate::domain::checks) fn new(trees: &'t BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> Self {
        let mut known: BTreeSet<String> = trees.keys().cloned().collect();
        known.extend(files.existing_paths().into_iter().map(str::to_owned));
        Self { trees, resolver: ModuleResolver::of_project(known, files) }
    }

    /// The parsed file that `specifier`, written in `from`, names.
    pub(in crate::domain::checks) fn target(&self, from: &str, specifier: &str) -> Option<&'t str> {
        let path = self.resolver.resolve(from, specifier)?;
        self.trees.get_key_value(&path).map(|(key, _)| key.as_str())
    }

    /// The imports of `from` of a named member (neither the default nor the namespace) that
    /// resolve to a parsed file other than `from`.
    pub fn named_imports(&self, from: &'t str) -> Vec<NamedImport<'t>> {
        imported_names(&self.trees[from])
            .into_iter()
            .filter(|name| name.member != NAMESPACE && name.member != DEFAULT)
            .filter_map(|name| {
                let target = self.target(from, &name.specifier).filter(|target| *target != from)?;
                Some(NamedImport { name, target })
            })
            .collect()
    }
}
