//! Measures what the related files hold, for `--verbose` only (#1395): remove with the fix.

use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowSite, Kind, SyntaxNode};
use std::collections::HashSet;

/// The bytes of the lists and texts below `nodes` that `seen` does not hold yet, and their nodes.
fn below(nodes: &[SyntaxNode], seen: &mut HashSet<usize>) -> (usize, usize) {
    let (mut count, mut bytes, mut pending) = (0, 0, vec![nodes]);
    while let Some(list) = pending.pop() {
        if list.is_empty() || !seen.insert(list.as_ptr() as usize) {
            continue;
        }
        count += list.len();
        bytes += 16 + size_of_val(list);
        for node in list {
            bytes += node.fields.iter().map(|(_, value)| size_of::<(Kind, String)>() + value.capacity()).sum::<usize>();
            pending.push(node.children.as_slice());
        }
    }
    (count, bytes)
}

fn site_bytes(site: &FlowSite) -> usize {
    size_of::<FlowSite>()
        + site.name.capacity()
        + site.qualifier.capacity()
        + site.receiver_type.as_ref().map_or(0, String::capacity)
        + site.annotations.iter().map(|text| size_of::<String>() + text.capacity()).sum::<usize>()
        + size_of_val(site.arguments.as_slice())
}

/// Logs the bytes of `trees` and of each part of `graphs`, by file.
pub(super) fn log<'a>(graphs: &[Vec<ControlFlowGraph>], trees: impl Iterator<Item = &'a SyntaxNode> + Clone) {
    if !log::log_enabled!(log::Level::Debug) {
        return;
    }
    let blocks = || graphs.iter().flatten().flat_map(|graph| graph.blocks());
    let mut seen = HashSet::new();
    let (nodes, tree_bytes) = trees.fold((0, 0), |sum, tree| {
        let found = below(std::slice::from_ref(tree), &mut seen);
        (sum.0 + found.0, sum.1 + found.1)
    });
    let mut held = HashSet::new();
    let (block_nodes, block_bytes) = blocks().fold((0, 0), |sum, block| {
        let found = below(&block.nodes, &mut held);
        (sum.0 + found.0, sum.1 + found.1)
    });
    log::debug!(
        "event=related-size nodes={nodes} tree_bytes={tree_bytes} block_nodes={block_nodes} block_node_bytes={block_bytes} statements={} blocks={} block_bytes={} sites={} site_bytes={} accesses={} access_bytes={}",
        blocks().map(|block| block.nodes.len()).sum::<usize>(),
        blocks().count(),
        blocks().map(|block| size_of::<BasicBlock>() + size_of_val(block.successors.as_slice())).sum::<usize>(),
        blocks().map(|block| block.sites.len()).sum::<usize>(),
        blocks().flat_map(|block| &block.sites).map(site_bytes).sum::<usize>(),
        blocks().map(|block| block.accesses.len()).sum::<usize>(),
        blocks().flat_map(|block| &block.accesses).map(|access| size_of_val(access) + access.name.capacity()).sum::<usize>(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    #[test]
    fn a_list_that_two_nodes_share_is_counted_once() {
        let shared = SyntaxNode { children: vec![SyntaxNode::leaf("name", Span::NOWHERE)].into(), ..SyntaxNode::leaf("call", Span::NOWHERE) };
        let mut seen = HashSet::new();
        assert_eq!(below(&[shared.clone(), shared], &mut seen).0, 3);
    }
}
