//! Variables read before a function assigns them, on every path or on some.
use super::bodies::own_scope;
use super::helpers::{bare_name, binding_targets, binding_value};
use super::returns::statement_leaves;
use super::support::Hit;
use crate::domain::flow::always_runs;
use std::collections::{BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, Span, SyntaxNode, VariableAccess,
};
use ward_analysis_engine::domain::check::{FlowView, leaves, text, visits};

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

/// The names every module starts with, which its code reads before it assigns them.
const MODULE_GLOBALS: [&str; 10] = [
    "__doc__",
    "__name__",
    "__file__",
    "__package__",
    "__spec__",
    "__loader__",
    "__path__",
    "__cached__",
    "__builtins__",
    "__annotations__",
];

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

/// The names that hold a non-empty literal wherever the file assigns them: every write of the name
/// is `name = [..]` (or a tuple, set or dict) with an element, so a loop over the name runs.
/// shortcut: a later `.clear()` or `.remove()` is not followed, upgrade when a report shows one.
fn filled_names(root: &SyntaxNode, flow: &FlowView) -> HashSet<String> {
    let mut literal: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for visit in visits(root, &|kind| kind == "expr_stmt") {
        let statement = visit.node;
        if always_runs(binding_value(statement)) {
            for name in binding_targets(statement).into_iter().filter_map(bare_name) {
                *literal.entry(name).or_default() += 1;
            }
        }
    }
    let mut writes: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for access in flow.graphs.iter().flat_map(|g| g.blocks()).flat_map(|b| &b.accesses) {
        if !matches!(access.kind, AccessKind::Read | AccessKind::Capture) {
            *writes.entry(access.name.as_str()).or_default() += 1;
        }
    }
    literal
        .into_iter()
        .filter(|(name, count)| writes.get(name.as_str()) == Some(count))
        .map(|(name, _)| name)
        .collect()
}

/// The targets of the `for` loops that may run zero times.
fn unsafe_targets(root: &SyntaxNode, literal: &HashSet<String>) -> HashSet<Span> {
    let mut spans = HashSet::new();
    for visit in visits(root, &|kind| kind == "for_stmt") {
        let parts = &visit.node.children;
        let target = parts.iter().find(|part| part.kind == "exprlist");
        let iterable = parts.iter().find(|part| part.kind == "testlist_star_expr");
        let (Some(target), Some(iterable)) = (target, iterable) else {
            continue;
        };
        if always_runs(iterable) || literal.contains(text(iterable).trim()) {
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

/// The `for` loops over a name that holds a non-empty literal, with the names they bind.
fn filled_for_loops(root: &SyntaxNode, literal: &HashSet<String>) -> Vec<EnteredLoop> {
    visits(root, &|kind| kind == "for_stmt")
        .into_iter()
        .filter_map(|visit| {
            let parts = &visit.node.children;
            let target = parts.iter().find(|part| part.kind == "exprlist")?;
            let iterable = parts.iter().find(|part| part.kind == "testlist_star_expr")?;
            literal.contains(text(iterable).trim()).then_some(())?;
            let mut names = Vec::new();
            collect_names(target, &mut names);
            Some(EnteredLoop { span: visit.node.span, names: names.into_iter().map(text).collect() })
        })
        .collect()
}

/// A `while` loop whose first test certainly holds, because the statement just before it assigned a
/// literal that makes it true (`token = True` then `while token is not None`), with the names its
/// body assigns. The body runs at least once, so those names are bound after the loop.
struct EnteredLoop {
    span: Span,
    names: BTreeSet<String>,
}

fn holds_for(condition: &str, name: &str) -> bool {
    [name.to_owned(), format!("{name}isnotNone"), format!("{name}!=None")].iter().any(|form| form == condition)
}

fn truthy_literal(value: &str) -> bool {
    matches!(value, "True") || value.parse::<f64>().is_ok_and(|number| number != 0.0)
}

fn entered_loops(root: &SyntaxNode, literal: &HashSet<String>) -> Vec<EnteredLoop> {
    let mut found = filled_for_loops(root, literal);
    for visit in visits(root, &|kind| kind == "while_stmt") {
        let Some(block) = visit.ancestors.iter().rev().find(|a| a.kind == "block" || a.kind == "file_input") else { continue };
        let siblings = statement_leaves(block);
        let Some(at) = siblings.iter().position(|s| std::ptr::eq(*s, visit.node)) else { continue };
        let Some(condition) = visit.node.children.iter().find(|c| c.kind == "namedexpr_test").map(text) else { continue };
        let assigned = at.checked_sub(1).and_then(|before| siblings.get(before)).filter(|s| s.kind == "expr_stmt");
        let seeded = assigned.is_some_and(|statement| {
            binding_targets(statement).into_iter().filter_map(bare_name).any(|name| {
                holds_for(&condition, &name) && statement.children.last().is_some_and(|value| truthy_literal(&text(value)))
            })
        });
        let body = visit.node.children.iter().find(|c| c.kind == "block");
        if !seeded || body.is_none_or(|b| text(b).contains("break")) {
            continue;
        }
        let names = body
            .map(|b| own_scope(b, &["expr_stmt"]))
            .unwrap_or_default()
            .into_iter()
            .flat_map(binding_targets)
            .filter_map(bare_name)
            .collect();
        found.push(EnteredLoop { span: visit.node.span, names });
    }
    found
}

/// The places after a `try` with a `finally` whose every handler leaves the block, with the names
/// its body assigns. The control-flow graph keeps one copy of the `finally`, which a `return` in a
/// handler also enters, so the code after the `try` seems reachable with the body half done. It runs
/// only when the body completed, so those names are bound there.
struct CompletedTry {
    from: usize,
    to: usize,
    names: BTreeSet<String>,
}

const LEAVES: [&str; 4] = ["return_stmt", "raise_stmt", "continue_stmt", "break_stmt"];

fn target_names(target: &SyntaxNode) -> Vec<String> {
    let words = leaves(target);
    let plain = words
        .iter()
        .all(|leaf| leaf.kind == "NAME" || ["(", ")", "[", "]", ","].contains(&text(leaf).as_str()));
    if plain {
        words.into_iter().filter(|leaf| leaf.kind == "NAME").map(text).collect()
    } else {
        Vec::new()
    }
}

fn assigned_directly(block: &SyntaxNode) -> impl Iterator<Item = String> + '_ {
    statement_leaves(block)
        .into_iter()
        .filter(|statement| statement.kind == "expr_stmt")
        .flat_map(binding_targets)
        .flat_map(target_names)
}

fn completed_tries(root: &SyntaxNode) -> Vec<CompletedTry> {
    visits(root, &|kind| kind == "try_stmt")
        .into_iter()
        .filter_map(|visit| {
            let node = visit.node;
            let has_token = |word: &str| node.children.iter().any(|c| c.children.is_empty() && text(c) == word);
            let blocks: Vec<&SyntaxNode> = node.children.iter().filter(|c| c.kind == "block").collect();
            let handlers = node.children.iter().filter(|c| c.kind == "except_clause").count();
            let leaves_block = |block: &&SyntaxNode| {
                statement_leaves(block).last().is_some_and(|last| LEAVES.contains(&last.kind.as_str()))
            };
            if !has_token("finally") || !blocks.iter().skip(1).take(handlers).all(leaves_block) {
                return None;
            }
            let mut names: BTreeSet<String> = assigned_directly(blocks.first()?).collect();
            if has_token("else") {
                names.extend(assigned_directly(blocks.get(handlers + 1)?));
            }
            let parent = visit.ancestors.iter().rev().find(|a| a.kind == "block" || a.kind == "file_input")?;
            let last = statement_leaves(parent).last()?.span.end_offset();
            Some(CompletedTry { from: node.span.end_offset(), to: last, names })
        })
        .collect()
}

/// The body of an `if` (not its `elif` branches): its test, where it runs, and the places of the
/// simple statements it holds directly, which run whenever the test holds.
struct IfBody {
    test: String,
    from: usize,
    to: usize,
    direct: Vec<(usize, usize)>,
}

const COMPOUND: &[&str] = &[
    "if_stmt", "for_stmt", "while_stmt", "try_stmt", "with_stmt", "match_stmt", "funcdef", "classdef",
];

/// Reads that repeat the test of the `if` that bound the name: `if ready: x = 1 ... if ready: use(x)`.
fn if_bodies(root: &SyntaxNode) -> Vec<IfBody> {
    visits(root, &|kind| kind == "if_stmt")
        .into_iter()
        .filter_map(|visit| {
            let test = visit.node.children.get(1).map(text)?;
            let body = visit.node.children.iter().find(|c| c.kind == "block")?;
            // The span of the block node is empty, so the body runs from its first statement to its last.
            let leaves = statement_leaves(body);
            let (first, last) = (leaves.first()?, leaves.last()?);
            let direct = leaves
                .iter()
                .filter(|leaf| !COMPOUND.contains(&leaf.kind.as_str()))
                .map(|leaf| (leaf.span.start_offset(), leaf.span.end_offset()))
                .collect();
            Some(IfBody { test, from: first.span.start_offset(), to: last.span.end_offset(), direct })
        })
        .collect()
}

/// A read inside an `if` that holds no assignment of the name, after another `if` with the same test
/// assigned it in a simple statement of its own body: when the read runs the test holds again, so the
/// name is bound as long as the test keeps its value.
fn repeats_binding_test(bodies: &[IfBody], writes: &[Span], read: &Span) -> bool {
    bodies.iter().any(|reader| {
        within(&(reader.from, reader.to), read)
            && !writes.iter().any(|w| within(&(reader.from, reader.to), w))
            && bodies.iter().any(|binder| {
                binder.test == reader.test
                    && binder.to < reader.from
                    && writes.iter().any(|w| binder.direct.iter().any(|d| within(d, w)))
            })
    })
}

fn within(body: &(usize, usize), place: &Span) -> bool {
    body.0 <= place.start_offset() && place.end_offset() <= body.1
}

fn writes_of(graph: &ControlFlowGraph, name: &str) -> Vec<Span> {
    graph
        .blocks()
        .iter()
        .flat_map(|block| &block.accesses)
        .filter(|a| !matches!(a.kind, AccessKind::Read | AccessKind::Capture) && a.name == name)
        .map(|a| a.span)
        .collect()
}

fn find(root: &SyntaxNode, flow: &FlowView, problem: Problem) -> Vec<Hit> {
    let tests = if_bodies(root);
    let filled = filled_names(root, flow);
    let loop_targets = unsafe_targets(root, &filled);
    let classes: Vec<Span> = visits(root, &|kind| kind == "classdef")
        .iter()
        .map(|visit| visit.node.span)
        .collect();
    let mut found = Vec::new();
    for graph in &flow.graphs {
        let mut locals = local_names(graph);
        if !graph.body().contains('#') {
            locals.retain(|name| !MODULE_GLOBALS.contains(name));
        }
        let outer = enclosing_names(graph, &flow.graphs, &classes);
        let entry = solve(graph, &loop_targets);
        for block in graph.blocks() {
            if let Some(start) = &entry[block.id] {
                let hits = reads(block, start, &locals, &outer, &loop_targets, problem);
                found.extend(hits.into_iter().filter(|hit| {
                    problem != Problem::PossiblyUnbound
                        || !repeats_binding_test(&tests, &writes_of(graph, &hit.value), &hit.span)
                }));
            }
        }
    }
    let entered = entered_loops(root, &filled);
    found.retain(|hit| {
        problem != Problem::PossiblyUnbound
            || !entered.iter().any(|run| hit.span.start_offset() >= run.span.end_offset() && run.names.contains(&hit.value))
    });
    let completed = completed_tries(root);
    found.retain(|hit| {
        problem != Problem::PossiblyUnbound
            || !completed.iter().any(|run| {
                run.from <= hit.span.start_offset()
                    && hit.span.end_offset() <= run.to
                    && run.names.contains(&hit.value)
            })
    });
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
