//! The backward flow of one type qualifier: for each local variable, what the code after a point
//! requires of it, always or never having the qualifier, with where it requires it.

use super::sites::QualSites;
use super::state::{Need, Needs, Sink, join_need, meet_need, merge};
use super::when::{Flow, When};
use crate::domain::checks::nullness::null_flow::events::{Kind, NullEvent, Operand};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowEdgeKind, SyntaxNode};

/// The solved backward flow of one body.
pub(super) struct QualBackward {
    entries: BTreeMap<usize, Needs>,
    points: BTreeMap<usize, Vec<Needs>>,
    empty: Needs,
}

impl QualBackward {
    /// Solves the flow of `graph`, whose events per block are `events`.
    pub(super) fn solve(
        graph: &ControlFlowGraph,
        events: &[Vec<NullEvent<'_>>],
        sites: &QualSites<'_>,
    ) -> Self {
        let mut solved = Self {
            entries: BTreeMap::new(),
            points: BTreeMap::new(),
            empty: Needs::new(),
        };
        let mut changed = true;
        while changed {
            changed = false;
            for block in graph.blocks().iter().rev() {
                let start = solved.walk(block, events, sites);
                if solved.entries.get(&block.id) != Some(&start) {
                    solved.entries.insert(block.id, start);
                    changed = true;
                }
            }
        }
        solved
    }

    /// The requirements before event `index` of `block`; the last index is the end.
    pub(super) fn before(&self, block: usize, index: usize) -> &Needs {
        self.points
            .get(&block)
            .and_then(|facts| facts.get(index))
            .unwrap_or(&self.empty)
    }

    fn out(&self, block: &BasicBlock) -> Needs {
        block
            .successors
            .iter()
            .filter(|edge| edge.kind != FlowEdgeKind::Exception)
            .fold(Needs::new(), |met, edge| {
                meet_need(&met, self.entries.get(&edge.target).unwrap_or(&self.empty))
            })
    }

    fn walk(
        &mut self,
        block: &BasicBlock,
        events: &[Vec<NullEvent<'_>>],
        sites: &QualSites<'_>,
    ) -> Needs {
        let events = events.get(block.id).map_or(&[][..], Vec::as_slice);
        let mut facts = vec![Needs::new(); events.len() + 1];
        facts[events.len()] = self.out(block);
        for (index, event) in events.iter().enumerate().rev() {
            facts[index] = step(&facts[index + 1], event, sites);
        }
        let start = facts[0].clone();
        self.points.insert(block.id, facts);
        start
    }
}

fn step(after: &Needs, event: &NullEvent<'_>, sites: &QualSites<'_>) -> Needs {
    let mut state = after.clone();
    match event.kind {
        Kind::Call => arguments(&mut state, event, sites),
        Kind::Return => require(&mut state, &event.operand, event.node, sites.return_need()),
        Kind::Store => require(
            &mut state,
            &event.operand,
            event.node,
            sites.field_need(&event.name),
        ),
        Kind::Write => copy_back(&mut state, event),
        Kind::Kill => {
            if let Some(variable) = event.variable {
                state.remove(&variable);
            }
        }
        Kind::Deref | Kind::Compare | Kind::Equality => {}
    }
    state
}

fn arguments(state: &mut Needs, call: &NullEvent<'_>, sites: &QualSites<'_>) {
    for (index, arg) in call.args.iter().enumerate() {
        require(
            state,
            &arg.operand,
            Some(arg.node),
            sites.parameter_need(call, index),
        );
    }
}

/// What the code needed of the variable after a write it needed of the value written.
fn copy_back(state: &mut Needs, event: &NullEvent<'_>) {
    let needed = event.variable.and_then(|variable| state.remove(&variable));
    if let (Some(needed), Some(source)) = (needed, event.operand.variable) {
        merge(state, source, needed, join_need);
    }
}

fn require(state: &mut Needs, operand: &Operand, node: Option<&SyntaxNode>, when: Option<When>) {
    let Some(when) = when else {
        return;
    };
    let flow = Flow::of(when);
    if flow == Flow::Unknown {
        return;
    }
    if let (Some(variable), Some(node)) = (operand.variable, node) {
        let need = Need {
            flow,
            sinks: BTreeSet::from([Sink {
                at: node.span,
                when,
            }]),
        };
        merge(state, variable, need, join_need);
    }
}
