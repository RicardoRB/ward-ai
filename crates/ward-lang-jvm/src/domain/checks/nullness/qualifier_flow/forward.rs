//! The forward flow of one type qualifier: for each local variable, what the values written to it
//! promise, with where they come from. A variable without an entry is unknown.

use super::sites::QualSites;
use super::state::{Held, Helds, meet_held};
use crate::domain::checks::nullness::null_flow::events::{Kind, NullEvent, Operand};
use std::collections::{BTreeMap, VecDeque};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowEdgeKind, SyntaxNode};

/// The forward flow of one body.
pub(super) struct QualForward<'g, 'a, 's> {
    graph: &'g ControlFlowGraph,
    events: &'g [Vec<NullEvent<'a>>],
    sites: &'g QualSites<'s>,
}

impl<'g, 'a, 's> QualForward<'g, 'a, 's> {
    /// The flow of `graph`, whose events per block are `events`.
    pub(super) const fn new(
        graph: &'g ControlFlowGraph,
        events: &'g [Vec<NullEvent<'a>>],
        sites: &'g QualSites<'s>,
    ) -> Self {
        Self {
            graph,
            events,
            sites,
        }
    }

    /// The events of block `id`.
    pub(super) fn events_of(&self, id: usize) -> &'g [NullEvent<'a>] {
        self.events.get(id).map_or(&[], Vec::as_slice)
    }

    /// The state at the start of each block that normal control flow reaches.
    pub(super) fn entries(&self, initial: &Helds) -> BTreeMap<usize, Helds> {
        let start = self.graph.entry();
        let mut entry = BTreeMap::from([(start, initial.clone())]);
        let mut pending = VecDeque::from([start]);
        while let Some(id) = pending.pop_front() {
            let Some(block) = self.graph.blocks().get(id) else {
                continue;
            };
            let mut out = entry.get(&id).cloned().unwrap_or_default();
            for event in self.events_of(id) {
                self.apply(&mut out, event);
            }
            for edge in &block.successors {
                if edge.kind != FlowEdgeKind::Exception && merge(&mut entry, edge.target, &out) {
                    pending.push_back(edge.target);
                }
            }
        }
        entry
    }

    /// Applies `event` to `state`.
    pub(super) fn apply(&self, state: &mut Helds, event: &NullEvent<'_>) {
        let Some(variable) = event.variable else {
            return;
        };
        if event.kind == Kind::Kill {
            state.remove(&variable);
        } else if event.kind == Kind::Write {
            match self.held(state, &event.operand, event.node) {
                Some(value) => state.insert(variable, value),
                None => state.remove(&variable),
            };
        }
    }

    /// What the value of `operand`, written as `node`, promises: a variable's value or a source's.
    pub(super) fn held(
        &self,
        state: &Helds,
        operand: &Operand,
        node: Option<&SyntaxNode>,
    ) -> Option<Held> {
        if let Some(variable) = operand.variable {
            return state.get(&variable).cloned();
        }
        self.sites
            .source_of(operand, node)
            .filter(|source| self.sites.tracked(source))
            .map(Held::of)
    }
}

fn merge(entry: &mut BTreeMap<usize, Helds>, target: usize, sent: &Helds) -> bool {
    let known = entry.get(&target);
    let merged = known.map_or_else(|| sent.clone(), |known| meet_held(known, sent));
    let changed = known != Some(&merged);
    if changed {
        entry.insert(target, merged);
    }
    changed
}
