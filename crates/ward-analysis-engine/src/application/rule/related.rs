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

/// The graphs of the files each unit reaches through its dependencies.
#[derive(Default)]
pub(super) struct Related {
    closure: BTreeMap<String, Vec<String>>,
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
        for edge in edges(units, dependencies, &summaries) {
            next.entry(edge.from).or_default().insert(edge.to);
        }
        let closure = units
            .iter()
            .map(|unit| (unit.path().to_owned(), closure_of(unit.path(), &next)))
            .collect();
        let digests = digests_of(units, &closure);
        let (graphs, trees) = lowered(units, frontends);
        Self {
            closure,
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

    /// The graphs of the files that the unit at `path` depends on, in path order.
    pub(super) fn of(&self, path: &str) -> Arc<Vec<ControlFlowGraph>> {
        Arc::new(
            self.closure
                .get(path)
                .into_iter()
                .flatten()
                .filter_map(|other| self.graphs.get(other))
                .flatten()
                .cloned()
                .collect(),
        )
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
