//! The check that reads the control-flow graphs of a unit for code no path reaches.
use super::rule_check::RuleCheck;
use crate::domain::views::UnitViews;
use super::walk::{spaced_text, text};
use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleMatch;
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{
    BasicBlock, ControlFlowGraph, SourceUnit, SyntaxNode,
};

/// Reports the first node of each block that no path from the entry reaches, unless an
/// unreachable block leads to it (only the start of a dead region is reported) or its text matches
/// the `exempt` pattern. A node whose spaced text matches the `hoisted` pattern (a declaration the
/// language runs before the block, as JavaScript's `var x;` and function declarations) is not dead
/// code: the first other node of the block is reported, and a block of only such nodes is not.
pub struct UnreachableCodeCheck {
    message: String,
    exempt: Option<JavaRegex>,
    hoisted: Option<JavaRegex>,
}

impl UnreachableCodeCheck {
    /// The check with the message of each finding, the pattern of the code it leaves alone, and
    /// the pattern of the declarations that are hoisted out of the dead code.
    #[must_use]
    pub fn new(message: String, exempt: Option<JavaRegex>, hoisted: Option<JavaRegex>) -> Self {
        Self { message, exempt, hoisted }
    }

    /// The first node of `block` that is not a hoisted declaration.
    fn first_dead<'b>(&self, block: &'b BasicBlock) -> Option<&'b SyntaxNode> {
        block
            .nodes
            .iter()
            .find(|node| !self.hoisted.as_ref().is_some_and(|h| h.is_match(&spaced_text(node))))
    }

    fn unreachable(&self, graph: &ControlFlowGraph) -> Vec<RuleMatch> {
        let live = reachable(graph);
        let dead: Vec<&BasicBlock> = graph.blocks().iter().filter(|b| !live.contains(&b.id)).collect();
        let led: HashSet<usize> = dead
            .iter()
            // a block of only hoisted declarations is not the start of dead code
            .filter(|b| b.nodes.is_empty() || self.first_dead(b).is_some())
            .flat_map(|b| b.successors.iter().map(|edge| edge.target))
            .collect();
        dead.iter()
            .filter(|b| !led.contains(&b.id))
            .filter_map(|b| self.first_dead(b))
            .filter(|first| !self.exempt.as_ref().is_some_and(|e| e.is_match(&text(first))))
            .map(|first| RuleMatch::at(first.span, self.message.clone()))
            .collect()
    }
}

impl RuleCheck for UnreachableCodeCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(&self, _root: &SyntaxNode, _unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        let Some(flow) = &views.flow else {
            return Vec::new();
        };
        let mut found: Vec<RuleMatch> = flow.graphs.iter().flat_map(|g| self.unreachable(g)).collect();
        found.sort_by_key(|m| m.span.map_or(0, |s| s.start_offset()));
        found
    }
}

fn reachable(graph: &ControlFlowGraph) -> HashSet<usize> {
    let mut seen = HashSet::new();
    let mut work = vec![graph.entry()];
    while let Some(id) = work.pop() {
        if seen.insert(id)
            && let Some(block) = graph.blocks().get(id)
        {
            work.extend(block.successors.iter().map(|edge| edge.target));
        }
    }
    seen
}
