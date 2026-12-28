//! Reports a dependency of a `package.json` section that no file of its package imports, as knip
//! reports an unused dependency. A package named in a script, a `lint-staged` command, a CI workflow
//! or a Git hook counts as used. A command that a source file starts counts as a command of a script
//! does: by the installed package that provides it, as a known binary, or by the name of the
//! package, whole or without its scope. A `@types` package
//! counts as used when the package it types is, and the root manifest counts the imports of every
//! file, since workspaces share root dependencies.
//!
//! shortcut: a dependency used only by a non-TypeScript config (JSON or YAML that names it as a
//! string) is reported; upgrade by reading those configs as knip's plugins do.

use super::facts::FileFacts;
use super::over_facts::{FactsCheck, OverFacts};
use super::reported_at;
use crate::domain::project::commands::{packages_of, words_of};
use crate::domain::project::implicit::{command_file_words, implied, peers_of};
use crate::domain::project::manifests::{Manifest, binary_providers, by_directory, command_lines, installed, nearest_entry};
use crate::domain::project::usage::imports_by_directory;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const TYPES: &str = "@types/";
const SCOPE_SEPARATOR: &str = "__";

/// Packages knip never reports, as its ignored dependencies: the tool itself and TypeScript.
const ALWAYS_USED: [&str; 2] = ["knip", "typescript"];

/// The check of one manifest section; `{value}` of the message is the dependency name.
#[derive(Debug, Clone)]
pub struct UnusedDependencyCheck {
    message: String,
    section: String,
}

impl UnusedDependencyCheck {
    /// The check with its message and the manifest section it checks, such as `dependencies`.
    #[must_use]
    pub const fn new(message: String, section: String) -> OverFacts<Self> {
        OverFacts(Self { message, section })
    }

    fn unused_in(
        &self,
        owner: &Manifest,
        used: &BTreeSet<String>,
        command_words: &BTreeSet<&str>,
        started: &BTreeSet<&str>,
    ) -> Vec<ProjectMatch> {
        let lines = command_lines(&owner.manifest);
        let mut tokens: BTreeSet<&str> = lines
            .iter()
            .map(String::as_str)
            .chain(started.iter().copied())
            .flat_map(words_of)
            .collect();
        tokens.extend(command_words);
        owner
            .manifest
            .entries(&self.section)
            .iter()
            .filter(|dependency| !is_used(&dependency.key, used, &tokens))
            .map(|d| reported_at(&owner.path, d.line, d.column, &self.message, &d.key))
            .collect()
    }
}

impl FactsCheck for UnusedDependencyCheck {
    fn join_facts(&self, facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let manifests = by_directory(files);
        let installed = installed(files);
        let imports = imports_by_directory(facts.iter().map(|(path, file)| (path.as_str(), file.modules.specifiers.as_slice(), &file.generated)), &manifests);
        let command_words = command_file_words(files);
        let words: Vec<&str> = command_words.iter().copied().collect();
        let providers = binary_providers(&installed);
        let run = packages_of(&words.join(" "), &providers);
        let started = started_by_directory(facts, &manifests);
        manifests
            .values()
            .flat_map(|owner| {
                let started = started_for(owner, &started);
                let mut used = used_by(owner, &imports, files, &installed);
                used.extend(run.iter().cloned());
                used.extend(started.iter().flat_map(|line| packages_of(line, &providers)));
                self.unused_in(owner, &used, &command_words, &started)
            })
            .collect()
    }
}

/// The command lines that the files of each workspace start.
fn started_by_directory<'f>(facts: &'f BTreeMap<String, FileFacts>, manifests: &BTreeMap<String, Manifest>) -> BTreeMap<String, BTreeSet<&'f str>> {
    let mut started: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for (path, file) in facts.iter().filter(|(_, file)| !file.started.is_empty()) {
        let Some((directory, _)) = nearest_entry(path, manifests) else { continue };
        started.entry(directory.clone()).or_default().extend(file.started.iter().map(String::as_str));
    }
    started
}

/// The command lines that count for a workspace, as its imports do: its own files, and for the
/// root manifest every file.
fn started_for<'f>(owner: &Manifest, started: &BTreeMap<String, BTreeSet<&'f str>>) -> BTreeSet<&'f str> {
    if owner.directory.is_empty() {
        started.values().flatten().copied().collect()
    } else {
        started.get(&owner.directory).cloned().unwrap_or_default()
    }
}

/// The packages a workspace uses: the ones its files import (the root manifest counts every file),
/// the ones it uses without an import, and the peers of those that are installed.
fn used_by(
    owner: &Manifest,
    imports: &BTreeMap<String, BTreeSet<String>>,
    files: &ProjectFiles,
    installed: &BTreeMap<String, Manifest>,
) -> BTreeSet<String> {
    let mut used: BTreeSet<String> = if owner.directory.is_empty() {
        imports.values().flatten().cloned().collect()
    } else {
        imports.get(&owner.directory).cloned().unwrap_or_default()
    };
    used.extend(implied(owner, files, installed));
    let peers = peers_of(&used, installed);
    used.extend(peers);
    used
}

fn is_used(name: &str, used: &BTreeSet<String>, scripts: &BTreeSet<&str>) -> bool {
    ALWAYS_USED.contains(&name)
        || used.contains(name)
        || scripts.contains(name)
        || scripts.contains(binary_of(name))
        || typed_package_used(name, used)
}

/// The command a scoped package conventionally installs, `tool` for `@scope/tool`, when no installed
/// package tells its `bin` field; a `@types` package installs none.
///
/// shortcut: a package whose command differs from its name stays unknown until `node_modules` is
/// installed; upgrade by reading the `bin` map of the installed package (`binary_providers`).
fn binary_of(name: &str) -> &str {
    match name.split_once('/') {
        Some((scope, tool)) if scope != "@types" => tool,
        _ => name,
    }
}

/// `@types/pkg` and `@types/scope__pkg` are used when `pkg` or `@scope/pkg` is.
fn typed_package_used(name: &str, used: &BTreeSet<String>) -> bool {
    let Some(typed) = name.strip_prefix(TYPES) else {
        return false;
    };
    let package = typed.split_once(SCOPE_SEPARATOR).map_or_else(
        || typed.to_owned(),
        |(scope, package)| format!("@{scope}/{package}"),
    );
    used.contains(&package)
}
