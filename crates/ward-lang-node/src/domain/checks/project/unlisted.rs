//! Reports a bare import of a package that no `package.json` at or above the importing file lists
//! in any dependency section, as knip reports an unlisted dependency: Node resolves a package
//! through the `node_modules` of every folder above the file, so a workspace package may use what
//! its parent workspaces declare, and a `deno.json` `imports` map declares a name for the files
//! below it. A file with no manifest above it, a Node built-in, a scheme specifier (`npm:`, `jsr:`,
//! `bun:`) and a `#` subpath import are never findings. A package that only a sibling workspace
//! lists is still reported.
//!
//! A type-only import is also declared by the package's `@types/` package.
//!
//! shortcut: an import through a tsconfig `paths` alias, or one that `baseUrl` resolves to a
//! file, is not a package and is never reported.

use super::reported;
use crate::domain::project::manifest::NodeManifest;
use crate::domain::project::manifests::{
    SECTIONS, directory_of, is_package_manifest, names, nearest,
};
use crate::domain::project::modules::scan;
use crate::domain::dependency::ModuleResolver;
use crate::domain::project::usage::package_name;
use crate::domain::types::types_name;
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
                    && !(module.kind == "type" && declared.contains(&format!("@types/{}", types_name(&name))))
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
        let denos = deno_imports_by_directory(files);
        let mut known: BTreeSet<String> = trees.keys().cloned().collect();
        known.extend(files.existing_paths().into_iter().map(str::to_owned));
        let resolver = ModuleResolver::of_project(known, files);
        trees
            .iter()
            .filter_map(|(path, tree)| {
                nearest(path, &listed)?;
                Some((path, tree, declared_above(path, &listed, &denos)))
            })
            .flat_map(|(path, tree, declared)| self.unlisted_in(path, tree, &declared, &resolver))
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

/// Each folder with a `deno.json` (or `deno.<name>.json`), with the package names its `imports` map declares.
fn deno_imports_by_directory(files: &ProjectFiles) -> BTreeMap<String, BTreeSet<String>> {
    files
        .paths()
        .filter(|path| {
            let name = path.rsplit('/').next().unwrap_or(path);
            name == "deno.jsonc" || (name.starts_with("deno.") && name.ends_with(".json"))
        })
        .filter_map(|path| {
            let manifest = NodeManifest::parse(files.text(path)?)?;
            let declared = manifest
                .entries("imports")
                .iter()
                .map(|entry| package_name(entry.key.trim_end_matches('/')))
                .filter(|name| !name.is_empty())
                .collect();
            Some((directory_of(path).to_owned(), declared))
        })
        .collect()
}

/// The names declared by the manifests of every folder at or above `path`, the folder itself
/// first: the package, then its parent workspaces up to the root.
fn declared_above(
    path: &str,
    listed: &BTreeMap<String, BTreeSet<String>>,
    denos: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeSet<String> {
    let mut declared = BTreeSet::new();
    let mut directory = directory_of(path);
    loop {
        declared.extend(listed.get(directory).into_iter().flatten().cloned());
        declared.extend(denos.get(directory).into_iter().flatten().cloned());
        if directory.is_empty() {
            return declared;
        }
        directory = directory_of(directory);
    }
}

/// The names a manifest lists, and its own name, which a file of the package may import.
fn listed_names(manifest: &NodeManifest) -> BTreeSet<String> {
    let mut listed = names(manifest, &SECTIONS);
    if let Some(name) = manifest.member(NAME) {
        listed.extend(name.value.text_leaves());
    }
    listed
}
