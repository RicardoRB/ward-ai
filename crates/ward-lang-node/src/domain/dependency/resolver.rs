//! Resolves the module references of TypeScript and JavaScript files to project files. A reference
//! that names nothing in the project, such as an external package or a built-in module, yields no
//! edge.

use super::layout::NodeProjectLayout;
use super::specifiers::{parse, resolve};
use crate::domain::project::paths::join;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{DependencyEdge, FileSummary};
use ward_analysis_api::domain::port::DependencyResolver;

/// The resolver over one project's layout.
pub struct NodeResolver {
    layout: NodeProjectLayout,
}

impl NodeResolver {
    /// The resolver over the project described by `layout`.
    #[must_use]
    pub const fn new(layout: NodeProjectLayout) -> Self {
        Self { layout }
    }
}

impl DependencyResolver for NodeResolver {
    fn resolve(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        summaries
            .iter()
            .flat_map(|summary| {
                summary.imports.iter().filter_map(|reference| {
                    let (kind, specifier) = parse(&reference.specifier)?;
                    let to = resolve(&self.layout, &summary.path, kind, specifier)?;
                    Some(DependencyEdge { from: summary.path.clone(), to, reference: reference.clone() })
                })
            })
            .collect()
    }

    /// The files that each workspace package's main, module, types and exports targets name; a
    /// target that is not an analysed file, such as a built output, declares no entry.
    fn entry_files(&self) -> BTreeSet<String> {
        self.layout
            .packages
            .iter()
            .flat_map(|package| {
                let fields = [&package.main, &package.module, &package.types].into_iter().flatten();
                let exports = package.exports.iter().flat_map(|(_, entries)| entries.iter().map(|entry| &entry.target));
                fields.chain(exports).filter_map(|target| join(&package.directory, target))
            })
            .filter(|path| self.layout.files.contains(path))
            .collect()
    }
}
