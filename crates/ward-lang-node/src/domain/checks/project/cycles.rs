//! Reports an import that leads back to its own file through other files of the project: a file
//! and the files it imports, directly or through others, that import it again.
//!
//! Only static imports and requires count, since a type-only import is erased and a dynamic import
//! runs later. A file that imports itself is the business of `no-self-import`.
//!
//! shortcut: resolves specifiers the way `unresolved` does (relative paths and tsconfig aliases);
//! upgrade by resolving package exports.

use super::facts::FileFacts;
use super::over_facts::{FactsCheck, OverFacts};
use super::reported;
use crate::domain::dependency::ModuleResolver;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::Span;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

/// The check; `{value}` of the message is the specifier of the import that closes the cycle.
#[derive(Debug, Clone)]
pub struct ImportCycleCheck {
    message: String,
}

impl ImportCycleCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> OverFacts<Self> {
        OverFacts(Self { message })
    }
}

/// One import of a file: the file it reaches, and how it is written.
struct Edge {
    target: String,
    specifier: String,
    span: Span,
}

/// The imports of each file that resolve to another file of the project.
fn graph(facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> BTreeMap<String, Vec<Edge>> {
    let paths: BTreeSet<String> = facts.keys().cloned().collect();
    let resolver = ModuleResolver::of_project(paths, files);
    facts
        .iter()
        .map(|(path, file)| {
            let edges = file
                .modules
                .specifiers
                .iter()
                .filter(|module| matches!(module.kind, "static" | "require"))
                .filter_map(|module| {
                    let target = resolver.resolve(path, &module.specifier)?;
                    (facts.contains_key(&target) && target != *path).then_some(Edge {
                        target,
                        specifier: module.specifier.clone(),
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
    let mut walk = Walk::default();
    for root in graph.keys() {
        if !walk.index.contains_key(root.as_str()) {
            walk.from(graph, root.as_str());
        }
    }
    walk.found
}

/// The state of the walk of Tarjan's algorithm.
#[derive(Default)]
struct Walk<'a> {
    index: BTreeMap<&'a str, usize>,
    low: BTreeMap<&'a str, usize>,
    open: Vec<&'a str>,
    on_stack: BTreeSet<&'a str>,
    found: BTreeMap<&'a str, usize>,
    components: usize,
}

impl<'a> Walk<'a> {
    fn from(&mut self, graph: &'a BTreeMap<String, Vec<Edge>>, root: &'a str) {
        let mut work: Vec<(&str, usize)> = vec![(root, 0)];
        while let Some((node, next)) = work.pop() {
            if next == 0 {
                self.enter(node);
            }
            if let Some(edge) = graph[node].get(next) {
                work.push((node, next + 1));
                self.follow(node, edge.target.as_str(), &mut work);
                continue;
            }
            if self.low[node] == self.index[node] {
                self.close(node);
            }
            if let Some(&(parent, _)) = work.last() {
                self.low.insert(parent, self.low[parent].min(self.low[node]));
            }
        }
    }

    fn enter(&mut self, node: &'a str) {
        self.index.insert(node, self.index.len());
        self.low.insert(node, self.index[node]);
        self.open.push(node);
        self.on_stack.insert(node);
    }

    fn follow(&mut self, node: &'a str, target: &'a str, work: &mut Vec<(&'a str, usize)>) {
        if !self.index.contains_key(target) {
            work.push((target, 0));
        } else if self.on_stack.contains(target) {
            self.low.insert(node, self.low[node].min(self.index[target]));
        }
    }

    /// Pops the component rooted at `node`; a component of two files or more is a cycle.
    fn close(&mut self, node: &'a str) {
        let mut members = Vec::new();
        while let Some(member) = self.open.pop() {
            self.on_stack.remove(member);
            members.push(member);
            if member == node {
                break;
            }
        }
        if members.len() > 1 {
            self.components += 1;
            let number = self.components;
            self.found.extend(members.into_iter().map(|member| (member, number)));
        }
    }
}

impl FactsCheck for ImportCycleCheck {
    fn join_facts(&self, facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let graph = graph(facts, files);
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
