//! Reports a bare import of a package that the nearest `package.json` of the importing file does
//! not list in any dependency section, as knip reports an unlisted dependency. A file with no
//! manifest above it, a Node built-in and a `#` subpath import are never findings.
//!
//! shortcut: checks the nearest manifest only, so a dependency that only the root manifest lists is
//! reported in a workspace package; a workspace-aware check would read the root manifest too. An
//! import through a tsconfig `paths` alias, or one that `baseUrl` resolves to a file, is not a
//! package and is never reported.

use super::reported;
use crate::domain::project::manifest::NodeManifest;
use crate::domain::project::manifests::{
    SECTIONS, directory_of, is_package_manifest, names, nearest,
};
use crate::domain::project::modules::scan;
use crate::domain::project::paths::ModuleResolver;
use crate::domain::project::usage::package_name;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const NAME: &str = "name";

/// The check; `{value}` of the message is the package name.
#[derive(Debug, Clone)]
pub struct UnlistedImportCheck {
    message: String,
}

impl UnlistedImportCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn unlisted_in(
        &self,
        path: &str,
        tree: &SyntaxNode,
        declared: &BTreeSet<String>,
        resolver: &ModuleResolver,
    ) -> Vec<ProjectMatch> {
        scan(tree)
            .specifiers
            .iter()
            .filter_map(|module| {
                let name = package_name(&module.specifier);
                (!name.is_empty()
                    && !declared.contains(&name)
                    && !is_alias(resolver, path, &module.specifier))
                    .then(|| reported(path, module.span, &self.message, &name))
            })
            .collect()
    }
}

impl ProjectCheck for UnlistedImportCheck {
    fn project(&self, _trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Vec::new()
    }

    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        let listed = listed_by_directory(files);
        let mut known: BTreeSet<String> = trees.keys().cloned().collect();
        known.extend(files.existing_paths().into_iter().map(str::to_owned));
        let resolver = ModuleResolver::of_project(known, files);
        trees
            .iter()
            .filter_map(|(path, tree)| {
                nearest(path, &listed).map(|declared| (path, tree, declared))
            })
            .flat_map(|(path, tree, declared)| self.unlisted_in(path, tree, declared, &resolver))
            .collect()
    }
}

/// An import that a tsconfig `paths` alias claims or that `baseUrl` resolves.
fn is_alias(resolver: &ModuleResolver, path: &str, specifier: &str) -> bool {
    resolver.declares_alias(path, specifier) || resolver.resolve(path, specifier).is_some()
}

/// Each manifest's directory, with the names it lists in any dependency section.
fn listed_by_directory(files: &ProjectFiles) -> BTreeMap<String, BTreeSet<String>> {
    files
        .paths()
        .filter(|path| is_package_manifest(path))
        .filter_map(|path| {
            let manifest = NodeManifest::parse(files.text(path)?)?;
            Some((directory_of(path).to_owned(), listed_names(&manifest)))
        })
        .collect()
}

/// The names a manifest lists, and its own name, which a file of the package may import.
fn listed_names(manifest: &NodeManifest) -> BTreeSet<String> {
    let mut listed = names(manifest, &SECTIONS);
    if let Some(name) = manifest.member(NAME) {
        listed.extend(name.value.text_leaves());
    }
    listed
}
