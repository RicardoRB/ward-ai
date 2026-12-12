//! Reports an import that leads back to its own file through other files of the project: a file
//! and the files it imports, directly or through others, that import it again.
//!
//! Only static imports and requires count, since a type-only import is erased and a dynamic import
//! runs later. A file that imports itself is the business of `no-self-import`.
//!
//! shortcut: resolves specifiers the way `unresolved` does (relative paths and tsconfig aliases);
//! upgrade by resolving package exports.

use super::reported;
use crate::domain::dependency::ModuleResolver;
use crate::domain::project::modules::scan;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

/// The check; `{value}` of the message is the specifier of the import that closes the cycle.
#[derive(Debug, Clone)]
pub struct ImportCycleCheck {
    message: String,
}

impl ImportCycleCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// One import of a file: the file it reaches, and how it is written.
struct Edge {
    target: String,
    specifier: String,
    span: Span,
}

/// The imports of each file that resolve to another file of the project.
fn graph(trees: &BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> BTreeMap<String, Vec<Edge>> {
    let paths: BTreeSet<String> = trees.keys().cloned().collect();
    let resolver = ModuleResolver::of_project(paths, files);
    trees
        .iter()
        .map(|(path, tree)| {
            let edges = scan(tree)
                .specifiers
                .into_iter()
                .filter(|module| matches!(module.kind, "static" | "require"))
                .filter_map(|module| {
                    let target = resolver.resolve(path, &module.specifier)?;
                    (trees.contains_key(&target) && target != *path).then_some(Edge {
                        target,
                        specifier: module.specifier,
                        span: module.span,
                    })
                })
                .collect();
            (path.clone(), edges)
        })
        .collect()
}

/// The files that sit in a strongly connected component of two files or more (Tarjan, without
/// recursion), each with the number of its component.
fn cyclic(graph: &BTreeMap<String, Vec<Edge>>) -> BTreeMap<&str, usize> {
    let mut index: BTreeMap<&str, usize> = BTreeMap::new();
    let mut low: BTreeMap<&str, usize> = BTreeMap::new();
    let mut open: Vec<&str> = Vec::new();
    let mut on_stack: BTreeSet<&str> = BTreeSet::new();
    let mut found: BTreeMap<&str, usize> = BTreeMap::new();
    let mut components = 0;
    for root in graph.keys() {
        if index.contains_key(root.as_str()) {
            continue;
        }
        let mut work: Vec<(&str, usize)> = vec![(root.as_str(), 0)];
        while let Some((node, next)) = work.pop() {
            if next == 0 {
                index.insert(node, index.len());
                low.insert(node, index[node]);
                open.push(node);
                on_stack.insert(node);
            }
            let edges = &graph[node];
            if let Some(edge) = edges.get(next) {
                work.push((node, next + 1));
                let target = edge.target.as_str();
                if !index.contains_key(target) {
                    work.push((target, 0));
                } else if on_stack.contains(target) {
                    low.insert(node, low[node].min(index[target]));
                }
                continue;
            }
            if low[node] == index[node] {
                let mut members = Vec::new();
                while let Some(member) = open.pop() {
                    on_stack.remove(member);
                    members.push(member);
                    if member == node {
                        break;
                    }
                }
                if members.len() > 1 {
                    components += 1;
                    found.extend(members.into_iter().map(|member| (member, components)));
                }
            }
            if let Some(&(parent, _)) = work.last() {
                low.insert(parent, low[parent].min(low[node]));
            }
        }
    }
    found
}

impl ProjectCheck for ImportCycleCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        self.project_with_files(trees, &ProjectFiles::empty())
    }

    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        let graph = graph(trees, files);
        let components = cyclic(&graph);
        graph
            .iter()
            .filter_map(|(path, edges)| {
                let own = components.get(path.as_str())?;
                let edge = edges.iter().find(|edge| components.get(edge.target.as_str()) == Some(own))?;
                Some(reported(path, edge.span, &self.message, &edge.specifier))
            })
            .collect()
    }
}
