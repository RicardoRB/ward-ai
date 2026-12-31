//! The files that a file runs or loads other than by a relative or tsconfig import: the loads of
//! [`crate::domain::project::loads`], the scripts its process calls name, and the targets of the
//! `imports` subpaths of its package that it imports. Knip takes each as an entry file.

use super::facts::FileFacts;
use crate::domain::dependency::ModuleResolver;
use crate::domain::project::entries::{entry_paths, named_by, resolve_from};
use crate::domain::project::manifests::{Manifest, by_directory, nearest};
use crate::domain::project::tool_commands;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::rule::ProjectFiles;

const SUBPATH: char = '#';
const IMPORTS: &str = "imports";
const WILDCARD: char = '*';

/// The entry files of the manifests and conventions, and those that the files of `facts` run or load.
pub(super) fn project_entries(facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles, resolver: &ModuleResolver) -> BTreeSet<String> {
    let paths: BTreeSet<String> = facts.keys().cloned().collect();
    let manifests = by_directory(files);
    let mut entries = entry_paths(files, &paths);
    for (path, file) in facts {
        entries.extend(referenced(path, file, &manifests, &paths, resolver));
    }
    entries
}

/// The project files that the file at `path` runs or loads.
pub(super) fn referenced(
    path: &str,
    file: &FileFacts,
    manifests: &BTreeMap<String, Manifest>,
    paths: &BTreeSet<String>,
    resolver: &ModuleResolver,
) -> BTreeSet<String> {
    let owner = nearest(path, manifests);
    let directory = owner.map_or("", |manifest| manifest.directory.as_str());
    let commands: Vec<_> = file.started.iter().map(|line| tool_commands::command(directory, line)).collect();
    let mut found = tool_commands::sources(&commands, paths);
    found.extend(file.loads.iter().filter_map(|specifier| resolver.resolve(path, specifier)));
    for module in &file.modules.specifiers {
        if module.specifier.starts_with(SUBPATH) {
            found.extend(owner.map(|manifest| subpath(manifest, &module.specifier, paths)).unwrap_or_default());
        }
    }
    found
}

/// The files that the `imports` field of `owner` gives the subpath `specifier`.
fn subpath(owner: &Manifest, specifier: &str, paths: &BTreeSet<String>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for member in owner.manifest.entries(IMPORTS) {
        let captured = match member.key.split_once(WILDCARD) {
            Some((prefix, suffix)) => specifier.strip_prefix(prefix).and_then(|rest| rest.strip_suffix(suffix)),
            None => (member.key == specifier).then_some(""),
        };
        let Some(captured) = captured else { continue };
        for target in member.value.text_leaves() {
            let target = resolve_from(&owner.directory, &target.replace(WILDCARD, captured));
            found.extend(named_by(&target, paths));
        }
    }
    found
}
