//! Reports a file that no entry point reaches through relative imports, as knip reports unused
//! files. Entry points are, by convention, index, test and config files.
//!
//! shortcut: reaches files through relative specifiers only, and treats built output (for example
//! `dist`) as no entry; upgrade by mapping build output to its source and reading framework plugins.

use crate::domain::project::entries::conventional_entries;
use crate::domain::project::modules::scan;
use crate::domain::project::paths::ModuleResolver;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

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
        let reached = reached(trees);
        let start = Span::new(1, 1, 1, 1, 0, 0).ok();
        trees
            .keys()
            .filter(|path| !reached.contains(*path))
            .map(|path| ProjectMatch {
                path: path.clone(),
                span: start,
                message: self.message.clone(),
            })
            .collect()
    }
}

/// The files the entry points reach through relative imports, the entries included.
fn reached(trees: &BTreeMap<String, SyntaxNode>) -> BTreeSet<String> {
    let resolver = ModuleResolver::new(trees.keys().cloned().collect());
    let mut reached = BTreeSet::new();
    let mut queue: VecDeque<String> = conventional_entries(trees.keys()).into_iter().collect();
    while let Some(path) = queue.pop_front() {
        if !reached.insert(path.clone()) {
            continue;
        }
        let Some(tree) = trees.get(&path) else {
            continue;
        };
        for module in scan(tree).specifiers {
            if module.specifier.starts_with('.') {
                queue.extend(resolver.resolve(&path, &module.specifier));
            }
        }
    }
    reached
}
