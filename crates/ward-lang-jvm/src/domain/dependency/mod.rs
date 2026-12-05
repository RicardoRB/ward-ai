//! The dependencies between the JVM files of a project: each Java and Kotlin file is summarised by
//! its package, imports, declarations and the names it reads, and linked to the files that declare
//! them. Both languages index one set of declarations, so a file of either language links to a file
//! of the other, and each file is resolved with the lookup order of its own language.

mod index;
mod java_resolution;
mod java_scan;
mod kotlin_resolution;
mod kotlin_scan;
mod names;

pub use index::JvmSourceRoot;
pub use java_scan::JavaFileSummarizer;
pub use kotlin_scan::KotlinFileSummarizer;

use index::JvmSourceIndex;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{DependencyEdge, FileSummary};
use ward_analysis_api::domain::port::DependencyResolver;

/// Links JVM files through the types they declare, seen from the source roots of the project.
#[derive(Debug, Clone, Default)]
pub struct JvmDependencyResolver {
    roots: Vec<JvmSourceRoot>,
}

impl JvmDependencyResolver {
    /// The resolver over the source `roots` of the project.
    #[must_use]
    pub fn new(roots: Vec<JvmSourceRoot>) -> Self {
        Self { roots }
    }
}

impl DependencyResolver for JvmDependencyResolver {
    fn resolve(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        let index = JvmSourceIndex::new(summaries, &self.roots);
        let mut seen = BTreeMap::new();
        let mut edges = Vec::new();
        for summary in summaries {
            let found = if summary.path.ends_with(".kt") {
                kotlin_resolution::edges(&index, summary)
            } else {
                java_resolution::edges(&index, summary)
            };
            for edge in found {
                if seen.insert((edge.from.clone(), edge.to.clone()), ()).is_none() {
                    edges.push(edge);
                }
            }
        }
        edges
    }
}
