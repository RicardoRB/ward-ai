//! A loop that control can enter but never leave: blocks reachable from the entry of a body from
//! which the exit of the body is not reachable. A loop whose blocks call a method or create an
//! object is left out, since the call may block, throw or end the program.
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{
    BasicBlock, ControlFlowGraph, FlowEdgeKind, SourceUnit, SyntaxNode,
};
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews, text};
use ward_analysis_engine::domain::rule::RuleMatch;

const CALLS: [&str; 2] = ["methodCall", "creator"];
const ALWAYS_TRUE: &str = "true";

/// The check: the loops of the bodies that nothing breaks out of.
pub struct NonTerminatingLoopCheck {
    message: String,
}

impl NonTerminatingLoopCheck {
    /// A check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for NonTerminatingLoopCheck {
    /// Finds nothing: without the graphs of the unit the check has nothing to read.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        _root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let Some(flow) = &views.flow else {
            return Vec::new();
        };
        flow.graphs
            .iter()
            .flat_map(trapped_loops_without_calls)
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

fn trapped_loops_without_calls(graph: &ControlFlowGraph) -> Vec<SyntaxNode> {
    trapped_loops(graph)
        .iter()
        .filter(|group| !calls_in(graph, group))
        .filter_map(|group| position(graph, group))
        .collect()
}

/// The loops, as groups of connected blocks, that can be entered but not left.
fn trapped_loops(graph: &ControlFlowGraph) -> Vec<BTreeSet<usize>> {
    let mut stuck = reach(graph, graph.entry(), false);
    for left in reach(graph, graph.exit(), true) {
        stuck.remove(&left);
    }
    let cyclic: BTreeSet<usize> = stuck
        .iter()
        .copied()
        .filter(|block| on_cycle(graph, *block, &stuck))
        .collect();
    let mut assigned = BTreeSet::new();
    let mut groups = Vec::new();
    for start in &cyclic {
        if assigned.insert(*start) {
            let group = connected(graph, *start, &cyclic);
            assigned.extend(group.iter().copied());
            groups.push(group);
        }
    }
    groups
}

fn on_cycle(graph: &ControlFlowGraph, block: usize, within: &BTreeSet<usize>) -> bool {
    let mut seen = BTreeSet::new();
    let mut pending: Vec<usize> = inside(graph, block, within);
    while let Some(next) = pending.pop() {
        if next == block {
            return true;
        }
        if seen.insert(next) {
            pending.extend(inside(graph, next, within));
        }
    }
    false
}

fn inside(graph: &ControlFlowGraph, block: usize, within: &BTreeSet<usize>) -> Vec<usize> {
    forward(graph, block)
        .into_iter()
        .filter(|next| within.contains(next))
        .collect()
}

fn reach(graph: &ControlFlowGraph, start: usize, backwards: bool) -> BTreeSet<usize> {
    let mut seen = BTreeSet::from([start]);
    let mut pending = vec![start];
    while let Some(block) = pending.pop() {
        for next in neighbours(graph, block, backwards) {
            if seen.insert(next) {
                pending.push(next);
            }
        }
    }
    seen
}

fn connected(graph: &ControlFlowGraph, start: usize, allowed: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut seen = BTreeSet::from([start]);
    let mut pending = vec![start];
    while let Some(block) = pending.pop() {
        let around = neighbours(graph, block, false)
            .into_iter()
            .chain(neighbours(graph, block, true));
        for next in around {
            if allowed.contains(&next) && seen.insert(next) {
                pending.push(next);
            }
        }
    }
    seen
}

fn neighbours(graph: &ControlFlowGraph, block: usize, backwards: bool) -> Vec<usize> {
    if !backwards {
        return forward(graph, block);
    }
    graph
        .blocks()
        .iter()
        .filter(|other| targets(other).contains(&block))
        .map(|other| other.id)
        .collect()
}

fn forward(graph: &ControlFlowGraph, block: usize) -> Vec<usize> {
    graph.blocks().get(block).map(targets).unwrap_or_default()
}

/// The blocks control can move to, without the false branch of a literal true.
fn targets(block: &BasicBlock) -> Vec<usize> {
    let always_true = block
        .nodes
        .last()
        .is_some_and(|node| text(node) == ALWAYS_TRUE);
    block
        .successors
        .iter()
        .filter(|edge| !(always_true && edge.kind == FlowEdgeKind::False))
        .map(|edge| edge.target)
        .collect()
}

/// The first node of the loop head, the block a back edge returns to.
fn position(graph: &ControlFlowGraph, group: &BTreeSet<usize>) -> Option<SyntaxNode> {
    let head = group.iter().copied().find(|block| {
        neighbours(graph, *block, true)
            .into_iter()
            .any(|from| group.contains(&from) && from >= *block)
    });
    head.into_iter()
        .chain(group.iter().copied())
        .find_map(|block| graph.blocks().get(block)?.nodes.first().cloned())
}

fn calls_in(graph: &ControlFlowGraph, group: &BTreeSet<usize>) -> bool {
    group
        .iter()
        .filter_map(|block| graph.blocks().get(*block))
        .flat_map(|block| block.nodes.iter())
        .any(|node| {
            CALLS.contains(&node.kind.as_str())
                || all_descendants(node)
                    .iter()
                    .any(|inner| CALLS.contains(&inner.kind.as_str()))
        })
}
