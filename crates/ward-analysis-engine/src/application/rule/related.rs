//! Gives a rule that follows calls into other files the graphs of the files its unit depends on,
//! directly or through others. Each file is parsed and lowered once per run; a file that does not
//! parse has no graphs.

use super::frontend::FrontendSupport;
use super::symbols::{edges, summaries};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use crate::domain::check::RelatedFile;
use crate::domain::flow::taint::may_vouch;

/// The graphs of the files each unit reaches through its dependencies.
#[derive(Default)]
pub(super) struct Related {
    closure: BTreeMap<String, Vec<String>>,
    /// The files that depend, directly or through others, on each file.
    dependents: BTreeMap<String, Vec<String>>,
    graphs: BTreeMap<String, Vec<ControlFlowGraph>>,
    trees: BTreeMap<String, Arc<RelatedFile>>,
    /// A digest of the text of each unit's closure, empty when it depends on no file.
    digests: BTreeMap<String, String>,
}

impl Related {
    /// Reads the dependencies of `units`; empty when `dependencies` is.
    pub(super) fn build(
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        dependencies: &[DependencySupport],
    ) -> Self {
        if dependencies.is_empty() {
            return Self::default();
        }
        let summaries = summaries(units, frontends, dependencies);
        let mut next: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut previous: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for edge in edges(units, dependencies, &summaries) {
            previous.entry(edge.to.clone()).or_default().insert(edge.from.clone());
            next.entry(edge.from).or_default().insert(edge.to);
        }
        let closure = units
            .iter()
            .map(|unit| (unit.path().to_owned(), closure_of(unit.path(), &next)))
            .collect();
        let dependents = previous
            .keys()
            .map(|path| (path.clone(), closure_of(path, &previous)))
            .collect();
        let digests = digests_of(units, &closure);
        let (graphs, trees) = lowered(units, frontends);
        Self {
            closure,
            dependents,
            graphs,
            trees,
            digests,
        }
    }

    /// What the unit at `path` reads from other files, as a digest of their text: part of the key
    /// of its cached outcome, so editing a dependency analyses the unit again.
    pub(super) fn digest_of(&self, path: &str) -> &str {
        self.digests.get(path).map_or("", String::as_str)
    }

    /// The files that the unit at `path` depends on and that parsed, with their trees, in path
    /// order.
    pub(super) fn files_of(&self, path: &str) -> Arc<Vec<Arc<RelatedFile>>> {
        Arc::new(
            self.closure
                .get(path)
                .into_iter()
                .flatten()
                .filter_map(|other| self.trees.get(other).cloned())
                .collect(),
        )
    }

    /// The graphs of the files that the unit at `path` depends on, in path order. When the unit's
    /// own graphs or theirs have a null check that a membership may vouch for, also the graphs of
    /// the files that depend on them: the proof reads every place that can write to the
    /// collection.
    pub(super) fn of(&self, path: &str, own: &[ControlFlowGraph]) -> Arc<Vec<ControlFlowGraph>> {
        let closure = self.closure.get(path).map_or(&[][..], Vec::as_slice);
        let mut related = self.graphs_of(closure);
        if may_vouch(own) || may_vouch(&related) {
            let around = self.dependents_around(path, closure);
            related.extend(self.graphs_of(&around));
        }
        Arc::new(related)
    }

    fn graphs_of<'p>(&self, paths: impl IntoIterator<Item = &'p String>) -> Vec<ControlFlowGraph> {
        paths.into_iter().filter_map(|other| self.graphs.get(other)).flatten().cloned().collect()
    }

    /// The files that depend, directly or through others, on the file at `path` or on a file it
    /// depends on, and are neither of those; in path order.
    fn dependents_around(&self, path: &str, closure: &[String]) -> BTreeSet<String> {
        let mut around: BTreeSet<&str> = closure.iter().map(String::as_str).collect();
        around.insert(path);
        around
            .iter()
            .flat_map(|file| self.dependents.get(*file).into_iter().flatten())
            .filter(|file| !around.contains(file.as_str()))
            .cloned()
            .collect()
    }
}

fn digests_of(
    units: &[SourceUnit],
    closure: &BTreeMap<String, Vec<String>>,
) -> BTreeMap<String, String> {
    let texts: BTreeMap<&str, String> = units
        .iter()
        .map(|unit| (unit.path(), sha256(unit.text())))
        .collect();
    closure
        .iter()
        .filter(|(_, files)| !files.is_empty())
        .map(|(path, files)| {
            let joined: String = files
                .iter()
                .map(|file| format!("{file}:{};", texts.get(file.as_str()).map_or("", String::as_str)))
                .collect();
            (path.clone(), sha256(&joined))
        })
        .collect()
}

fn closure_of(path: &str, next: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut pending: Vec<&String> = next.get(path).into_iter().flatten().collect();
    while let Some(file) = pending.pop() {
        if file != path && seen.insert(file.clone()) {
            pending.extend(next.get(file).into_iter().flatten());
        }
    }
    seen.into_iter().collect()
}

/// The graphs and the tree of each unit that parses.
type Lowered = (BTreeMap<String, Vec<ControlFlowGraph>>, BTreeMap<String, Arc<RelatedFile>>);

fn lowered(units: &[SourceUnit], frontends: &[FrontendSupport]) -> Lowered {
    let mut graphs = BTreeMap::new();
    let mut trees = BTreeMap::new();
    for unit in units {
        let Some(support) = frontends.iter().find(|f| f.language() == unit.language()) else {
            continue;
        };
        let Some(lowering) = support.flow() else {
            continue;
        };
        let Some(parsed) = support.parse(unit) else {
            continue;
        };
        if parsed.diagnostics.is_empty() {
            graphs.insert(
                unit.path().to_owned(),
                lowering.lower(unit, &parsed.tree).graphs,
            );
            let file = RelatedFile {
                unit: unit.clone(),
                tree: parsed.tree,
            };
            trees.insert(unit.path().to_owned(), Arc::new(file));
        }
    }
    (graphs, trees)
}
