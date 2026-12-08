//! Drops the blocks that nothing reaches and that hold nothing.

use super::cfg_builder::ControlFlowBuilder;
use super::flow::{FlowEdge, FlowSite, VariableAccess};
use super::flow_graph::BasicBlock;
use super::syntax::SyntaxNode;

/// The blocks that stay, numbered again in their old order. The entry and the exit always stay.
pub(super) fn compact(
    nodes: &[Vec<SyntaxNode>],
    edges: &[Vec<FlowEdge>],
    accesses: &[Vec<VariableAccess>],
    sites: &[Vec<FlowSite>],
) -> Vec<BasicBlock> {
    let reached = reachable_from_entry(edges);
    let mut new_id = vec![None; nodes.len()];
    let mut next = 0;
    for (id, slot) in new_id.iter_mut().enumerate() {
        let keep = id == ControlFlowBuilder::ENTRY
            || id == ControlFlowBuilder::EXIT
            || reached[id]
            || !nodes[id].is_empty();
        if keep {
            *slot = Some(next);
            next += 1;
        }
    }
    let mut blocks = Vec::with_capacity(next);
    for (id, renumbered) in new_id.iter().enumerate() {
        if let Some(number) = *renumbered {
            blocks.push(BasicBlock {
                id: number,
                nodes: nodes[id].as_slice().into(),
                successors: renumber(&edges[id], &new_id),
                accesses: accesses[id].clone(),
                sites: sites[id].clone(),
            });
        }
    }
    blocks
}

fn reachable_from_entry(edges: &[Vec<FlowEdge>]) -> Vec<bool> {
    let mut reached = vec![false; edges.len()];
    let mut pending = vec![ControlFlowBuilder::ENTRY];
    while let Some(id) = pending.pop() {
        if !reached[id] {
            reached[id] = true;
            pending.extend(edges[id].iter().map(|edge| edge.target));
        }
    }
    reached
}

fn renumber(outgoing: &[FlowEdge], new_id: &[Option<usize>]) -> Vec<FlowEdge> {
    outgoing
        .iter()
        .filter_map(|edge| {
            new_id[edge.target].map(|target| FlowEdge {
                target,
                kind: edge.kind,
            })
        })
        .collect()
}
