//! Variables read before a function assigns them, on every path or on some.
use super::support::Hit;
use crate::domain::flow::always_runs;
use std::collections::{BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, Span, SyntaxNode, VariableAccess,
};
use ward_analysis_engine::domain::check::{FlowView, visits};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Problem {
    NeverBound,
    PossiblyUnbound,
    LoopVariable,
}

/// The names that are bound on every path, on some path, and by a plain assignment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct State {
    must: BTreeSet<String>,
    may: BTreeSet<String>,
    plain: BTreeSet<String>,
}

impl State {
    fn problem_of(&self, name: &str) -> Option<Problem> {
        if !self.may.contains(name) {
            Some(Problem::NeverBound)
        } else if self.must.contains(name) {
            None
        } else if self.plain.contains(name) {
            Some(Problem::PossiblyUnbound)
        } else {
            Some(Problem::LoopVariable)
        }
    }

    fn apply(&mut self, access: &VariableAccess, loop_targets: &HashSet<Span>) {
        let name = &access.name;
        match access.kind {
            AccessKind::Write | AccessKind::Parameter => {
                self.must.insert(name.clone());
                self.may.insert(name.clone());
                if loop_targets.contains(&access.span) {
                    self.plain.remove(name);
                } else {
                    self.plain.insert(name.clone());
                }
            }
            AccessKind::Declare => {
                self.must.remove(name);
                self.may.remove(name);
                self.plain.remove(name);
            }
            AccessKind::Read | AccessKind::Capture => {}
        }
    }

    /// Joins `exit` into `self`; whether anything changed.
    fn join(&mut self, exit: &State) -> bool {
        let must: BTreeSet<String> = self.must.intersection(&exit.must).cloned().collect();
        let may: BTreeSet<String> = self.may.union(&exit.may).cloned().collect();
        let plain: BTreeSet<String> = self.plain.union(&exit.plain).cloned().collect();
        let next = Self { must, may, plain };
        let changed = next != *self;
        *self = next;
        changed
    }
}

fn exit_state(block: &BasicBlock, start: &State, loop_targets: &HashSet<Span>) -> State {
    let mut exit = start.clone();
    for access in &block.accesses {
        exit.apply(access, loop_targets);
    }
    exit
}

fn solve(graph: &ControlFlowGraph, loop_targets: &HashSet<Span>) -> Vec<Option<State>> {
    let mut entry: Vec<Option<State>> = vec![None; graph.blocks().len()];
    entry[graph.entry()] = Some(State::default());
    let mut changed = true;
    while changed {
        changed = false;
        for block in graph.blocks() {
            let Some(start) = entry[block.id].clone() else {
                continue;
            };
            let exit = exit_state(block, &start, loop_targets);
            for edge in &block.successors {
                changed |= match &mut entry[edge.target] {
                    Some(current) => current.join(&exit),
                    slot @ None => {
                        *slot = Some(exit.clone());
                        true
                    }
                };
            }
        }
    }
    entry
}

fn local_names(graph: &ControlFlowGraph) -> HashSet<&str> {
    graph
        .blocks()
        .iter()
        .flat_map(|block| &block.accesses)
        .filter(|access| !matches!(access.kind, AccessKind::Read | AccessKind::Capture))
        .map(|access| access.name.as_str())
        .collect()
}

fn reads(
    block: &BasicBlock,
    start: &State,
    locals: &HashSet<&str>,
    outer: &HashSet<&str>,
    loop_targets: &HashSet<Span>,
    problem: Problem,
) -> Vec<Hit> {
    let mut state = start.clone();
    let mut found = Vec::new();
    for access in &block.accesses {
        if access.kind == AccessKind::Read
            && locals.contains(access.name.as_str())
            && !outer.contains(access.name.as_str())
            && state.problem_of(&access.name) == Some(problem)
        {
            found.push(Hit::with(access.span, access.name.clone()));
        }
        state.apply(access, loop_targets);
    }
    found
}

fn collect_names<'t>(node: &'t SyntaxNode, names: &mut Vec<&'t SyntaxNode>) {
    if node.kind == "name" {
        names.push(node);
    } else if !matches!(node.kind.as_str(), "trailer" | "funcdef" | "classdef") {
        for child in &node.children {
            collect_names(child, names);
        }
    }
}

/// The targets of the `for` loops that may run zero times.
fn unsafe_targets(root: &SyntaxNode) -> HashSet<Span> {
    let mut spans = HashSet::new();
    for visit in visits(root, &|kind| kind == "for_stmt") {
        let parts = &visit.node.children;
        let target = parts.iter().find(|part| part.kind == "exprlist");
        let iterable = parts.iter().find(|part| part.kind == "testlist_star_expr");
        let (Some(target), Some(iterable)) = (target, iterable) else {
            continue;
        };
        if always_runs(iterable) {
            continue;
        }
        let mut names = Vec::new();
        collect_names(target, &mut names);
        spans.extend(names.into_iter().map(|name| name.span));
    }
    spans
}

fn contains(outer: &Span, inner: &Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// For a class body, the names its enclosing bodies bind: a read that is not bound yet in the
/// class resolves to them, so `Name = Name` re-exports an outer name instead of failing.
fn enclosing_names<'g>(
    graph: &ControlFlowGraph,
    graphs: &'g [ControlFlowGraph],
    classes: &[Span],
) -> HashSet<&'g str> {
    let is_class = classes.iter().any(|c| contains(c, &graph.span()) && contains(&graph.span(), c));
    if !is_class {
        return HashSet::new();
    }
    graphs
        .iter()
        .filter(|g| g.span() != graph.span() && contains(&g.span(), &graph.span()))
        .flat_map(local_names)
        .collect()
}

fn find(root: &SyntaxNode, flow: &FlowView, problem: Problem) -> Vec<Hit> {
    let loop_targets = unsafe_targets(root);
    let classes: Vec<Span> = visits(root, &|kind| kind == "classdef")
        .iter()
        .map(|visit| visit.node.span)
        .collect();
    let mut found = Vec::new();
    for graph in &flow.graphs {
        let locals = local_names(graph);
        let outer = enclosing_names(graph, &flow.graphs, &classes);
        let entry = solve(graph, &loop_targets);
        for block in graph.blocks() {
            if let Some(start) = &entry[block.id] {
                found.extend(reads(block, start, &locals, &outer, &loop_targets, problem));
            }
        }
    }
    found.sort_by_key(|hit| hit.span.start_offset());
    found
}

/// A local read when no path to it assigns it.
pub fn used_before_assignment(root: &SyntaxNode, flow: &FlowView) -> Vec<Hit> {
    find(root, flow, Problem::NeverBound)
}

/// A local read when some path to it does not assign it.
pub fn possibly_used_before_assignment(root: &SyntaxNode, flow: &FlowView) -> Vec<Hit> {
    find(root, flow, Problem::PossiblyUnbound)
}

/// A `for` target read after a loop that may have run zero times.
pub fn undefined_loop_variable(root: &SyntaxNode, flow: &FlowView) -> Vec<Hit> {
    find(root, flow, Problem::LoopVariable)
}
