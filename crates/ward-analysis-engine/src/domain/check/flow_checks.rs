//! The checks that read the control-flow graphs of a unit: code no path reaches, and an
//! assignment whose value no later read sees.
use super::rule_check::RuleCheck;
use super::views::UnitViews;
use super::walk::{text, visits};
use crate::domain::flow::{AccessSite, ReachingDefinitions};
use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleMatch;
use std::collections::{BTreeMap, HashSet};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, SourceUnit, Span, SyntaxNode, VariableAccess,
};

/// Reports the first node of each block that no path from the entry reaches, unless an
/// unreachable block leads to it (only the start of a dead region is reported) or its text matches
/// the `exempt` pattern.
pub struct UnreachableCodeCheck {
    message: String,
    exempt: Option<JavaRegex>,
}

impl UnreachableCodeCheck {
    /// The check with the message of each finding and the pattern of the code it leaves alone.
    #[must_use]
    pub fn new(message: String, exempt: Option<JavaRegex>) -> Self {
        Self { message, exempt }
    }

    fn unreachable(&self, graph: &ControlFlowGraph) -> Vec<RuleMatch> {
        let live = reachable(graph);
        let dead: Vec<&BasicBlock> = graph.blocks().iter().filter(|b| !live.contains(&b.id)).collect();
        let led: HashSet<usize> = dead
            .iter()
            .flat_map(|b| b.successors.iter().map(|edge| edge.target))
            .collect();
        dead.iter()
            .filter(|b| !led.contains(&b.id))
            .filter_map(|b| b.nodes.first())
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

const NAME: &str = "{value}";
const EXEMPT_PREFIXES: [&str; 3] = ["_", "ignored", "unused"];

/// Reports a write that no read sees: one a later write hides on some path, or an assignment
/// (not a declaration) of a name that is not marked unused. A variable a closure captures, or one
/// a `finally` block reads after the write, is left alone.
pub struct UnusedAssignmentCheck {
    message: String,
}

impl UnusedAssignmentCheck {
    /// The check with the message of each finding, where `{value}` is the variable's name.
    #[must_use]
    pub fn new(message: String) -> Self {
        Self { message }
    }

    fn unused(&self, graph: &ControlFlowGraph, finallies: &[Span]) -> Vec<RuleMatch> {
        let reaching = ReachingDefinitions::of(graph);
        let mut used: BTreeMap<(usize, usize), bool> =
            reaching.definitions().iter().map(|d| (d.key(), false)).collect();
        for site in reaching.uses() {
            for definition in reaching.reaching(site) {
                used.insert(definition.key(), true);
            }
        }
        let captured = declarations(graph, |a| a.kind == AccessKind::Capture);
        let read_in_finally = declarations(graph, |a| {
            a.kind == AccessKind::Read && finallies.iter().any(|f| contains(*f, a.span))
        });
        reaching
            .definitions()
            .iter()
            .filter(|d| !used.get(&d.key()).copied().unwrap_or(false))
            .filter(|d| !captured.contains(&d.access.declaration))
            .filter(|d| {
                !(read_in_finally.contains(&d.access.declaration)
                    && finallies.iter().any(|f| d.access.span.end_offset() <= f.start_offset()))
            })
            .filter(|d| reportable(d, &reaching))
            .map(|d| RuleMatch::at(d.access.span, self.message.replace(NAME, &d.access.name)))
            .collect()
    }
}

impl RuleCheck for UnusedAssignmentCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(&self, root: &SyntaxNode, _unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        let Some(flow) = &views.flow else {
            return Vec::new();
        };
        let finallies: Vec<Span> = visits(root, &|kind| kind == "finallyBlock")
            .iter()
            .map(|visit| visit.node.span)
            .collect();
        let mut found: Vec<RuleMatch> = flow.graphs.iter().flat_map(|g| self.unused(g, &finallies)).collect();
        found.sort_by_key(|m| m.span.map_or(0, |s| s.start_offset()));
        found
    }
}

fn reportable(definition: &AccessSite, reaching: &ReachingDefinitions) -> bool {
    let access = &definition.access;
    reaching.overwritten(definition) || is_assignment(access) && !exempt(&access.name)
}

fn is_assignment(access: &VariableAccess) -> bool {
    access.kind == AccessKind::Write && access.span != access.declaration
}

fn exempt(name: &str) -> bool {
    EXEMPT_PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

fn declarations(graph: &ControlFlowGraph, wanted: impl Fn(&VariableAccess) -> bool) -> HashSet<Span> {
    graph
        .blocks()
        .iter()
        .flat_map(|b| b.accesses.iter())
        .filter(|a| wanted(a))
        .map(|a| a.declaration)
        .collect()
}

fn contains(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}
