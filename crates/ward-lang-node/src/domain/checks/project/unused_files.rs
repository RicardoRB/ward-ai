//! Reports a file that no entry point reaches through relative imports, as knip reports unused
//! files. Entry points are the manifest fields that name a file, the files that scripts, README run
//! commands and the tsconfig of a script name, and by convention index, test and config files. A
//! reference with a computed relative name (`import(`./${name}.js`)`) reaches the files it can load. A file of a framework workspace is silent: its entries follow the framework's
//! conventions.
//!
//! shortcut: reaches files through relative specifiers only, and treats built output (for example
//! `dist`) as no entry; upgrade by mapping build output to its source and reading framework plugins.

use crate::domain::project::dynamic_paths::loadable;
use crate::domain::project::entries::entry_paths;
use crate::domain::project::frameworks::is_framework_workspace;
use crate::domain::project::manifests::{Manifest, by_directory, nearest};
use crate::domain::project::modules::scan;
use crate::domain::dependency::ModuleResolver;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

/// The check; the message is reported at the start of each unused file.
#[derive(Debug, Clone)]
pub struct UnusedFileCheck {
    message: String,
}

impl UnusedFileCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl ProjectCheck for UnusedFileCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.project_with_files(trees, &ProjectFiles::empty())
    }

    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        let reached = reached(trees, files);
        let manifests = by_directory(files);
        let start = Span::new(1, 1, 1, 1, 0, 0).ok();
        trees
            .keys()
            .filter(|path| !reached.contains(*path) && !in_framework_workspace(path, &manifests))
            .map(|path| ProjectMatch {
                path: path.clone(),
                span: start,
                message: self.message.clone(),
            })
            .collect()
    }
}

/// Whether the nearest manifest of `path` depends on a framework whose entries Ward does not model.
fn in_framework_workspace(path: &str, manifests: &BTreeMap<String, Manifest>) -> bool {
    nearest(path, manifests).is_some_and(is_framework_workspace)
}

/// The files the entry points reach through relative and tsconfig imports, the entries included.
fn reached(trees: &BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> BTreeSet<String> {
    let paths: BTreeSet<String> = trees.keys().cloned().collect();
    let mut queue: VecDeque<String> = entry_paths(files, &paths).into_iter().collect();
    let resolver = ModuleResolver::of_project(paths.clone(), files);
    let mut reached = BTreeSet::new();
    while let Some(path) = queue.pop_front() {
        if !reached.insert(path.clone()) {
            continue;
        }
        let Some(tree) = trees.get(&path) else {
            continue;
        };
        for module in scan(tree).specifiers {
            queue.extend(resolver.resolve(&path, &module.specifier));
        }
        queue.extend(loadable(tree, &path, &paths));
    }
    reached
}
