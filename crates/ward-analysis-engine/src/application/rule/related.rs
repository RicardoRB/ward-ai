//! Gives a rule that follows calls into other files the graphs of the files its unit depends on,
//! directly or through others. Each file is parsed and lowered once per run; a file that does not
//! parse has no graphs.

use super::frontend::FrontendSupport;
use super::symbols::{edges, summaries};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;

/// The graphs of the files each unit reaches through its dependencies.
#[derive(Default)]
pub(super) struct Related {
    closure: BTreeMap<String, Vec<String>>,
    graphs: BTreeMap<String, Vec<ControlFlowGraph>>,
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
        Self {
            closure,
            graphs: lowered(units, frontends),
        }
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

fn lowered(
    units: &[SourceUnit],
    frontends: &[FrontendSupport],
) -> BTreeMap<String, Vec<ControlFlowGraph>> {
    let mut graphs = BTreeMap::new();
    for unit in units {
        let Some(support) = frontends.iter().find(|f| f.language() == unit.language()) else {
            continue;
        };
        let Some(lowering) = support.flow() else {
            continue;
        };
        let parsed = support.frontend().parse(unit);
        if parsed.diagnostics.is_empty() {
            graphs.insert(
                unit.path().to_owned(),
                lowering.lower(unit, &parsed.tree).graphs,
            );
        }
    }
    graphs
}
