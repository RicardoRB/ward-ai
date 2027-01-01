//! Resolves the module references of TypeScript and JavaScript files to project files. A reference
//! that names nothing in the project, such as an external package or a built-in module, yields no
//! edge.

use super::layout::NodeProjectLayout;
use super::specifiers::{parse, resolve};
use crate::domain::project::paths::join;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{DependencyEdge, FileSummary};
use ward_analysis_api::domain::port::DependencyResolver;

const REQUIRE: &str = "require";
const STATIC: &str = "static";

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

impl NodeResolver {
    /// The edge to the file that each `require` of `summary` names when resolved as an `import`.
    fn read_for_requires<'a>(&'a self, summary: &'a FileSummary) -> impl Iterator<Item = DependencyEdge> + 'a {
        summary.imports.iter().filter_map(|reference| {
            let specifier = parse(&reference.specifier).and_then(|(kind, specifier)| (kind == REQUIRE).then_some(specifier))?;
            let to = resolve(&self.layout, &summary.path, STATIC, specifier)?;
            Some(DependencyEdge { from: summary.path.clone(), to, reference: reference.clone() })
        })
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

    /// Also the file that the type facts read for a `require`, which they resolve as an `import`:
    /// a workspace package may name another file for each.
    fn flow_edges(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        let mut edges = self.resolve(summaries);
        let read: Vec<DependencyEdge> = summaries.iter().flat_map(|summary| self.read_for_requires(summary)).filter(|edge| !edges.contains(edge)).collect();
        edges.extend(read);
        edges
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
