//! Lets a method that checks its parameter against an allow-list vouch for the argument of its
//! callers. The frontend marks a check that leaves its variable clean with a site named
//! `<allow-listed>`, whose qualifier is the variable. A method checks a parameter when every path
//! that returns from it, rather than throws, passes that mark and nothing else assigns the
//! parameter. After a call to such a method, the caller's argument, when it is a bare local
//! variable, is written clean, as the frontend does for a check in the caller itself.

use super::entry::TaintEntry;
use super::local::LocalMethod;
use super::shared::Reused;
use super::spans::contains;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, FlowEdgeKind, FlowSite, FlowSiteKind, Span,
    VariableAccess,
};

/// The name of the site that a frontend gives an allow-list check that leaves a value clean.
pub(super) const GUARD: &str = "<allow-listed>";

/// The write sits past every node (offsets are 32-bit), so no statement contains it and it takes no taint.
const PAST_END: usize = u32::MAX as usize;

/// A method with the argument positions it checks.
pub(super) struct Checking<'a> {
    method: &'a LocalMethod,
    parameters: Cow<'a, BTreeSet<usize>>,
}

/// Whether a call at `site` can be a call of `method`. A call of a function of another module names
/// that module as its receiver type, as the summaries match it (0.12.x renames such a call to its
/// owner in `DispatchedCalls`).
pub(super) fn calls(method: &LocalMethod, site: &FlowSite) -> bool {
    method.arity == site.arguments.len()
        && method.qualifiers().into_iter().any(|qualifier| {
            let receiver = method.receiver().filter(|owner| *owner == qualifier);
            TaintEntry::new(
                FlowSiteKind::Call,
                method.name.clone(),
                receiver,
                Some(qualifier),
                Vec::new(),
            )
            .matches(site)
        })
}

/// The methods of `methods` that check an argument, read once for all the graphs of a file; a
/// reached method's parameters are read from `reused`.
pub(super) fn checking<'a>(methods: &'a BTreeMap<String, LocalMethod>, reused: Option<&'a Reused<'a>>) -> Vec<Checking<'a>> {
    methods
        .values()
        .enumerate()
        .map(|(index, method)| Checking {
            method,
            parameters: match reused.and_then(|reused| reused.at[index].map(|at| &reused.facts.checked[at])) {
                Some(parameters) => Cow::Borrowed(&**parameters),
                None => Cow::Owned(checked_parameters(method)),
            },
        })
        .filter(|candidate| !candidate.parameters.is_empty())
        .collect()
}

/// The graph with a clean write after each call to a method of `checking`; the graph itself when
/// no method checks an argument.
pub(super) fn apply<'g>(graph: &'g ControlFlowGraph, checking: &[Checking<'_>]) -> Cow<'g, ControlFlowGraph> {
    if checking.is_empty() {
        return Cow::Borrowed(graph);
    }
    let blocks: Vec<BasicBlock> = graph
        .blocks()
        .iter()
        .map(|block| apply_block(block, checking))
        .collect();
    if blocks.as_slice() == graph.blocks() {
        return Cow::Borrowed(graph);
    }
    ControlFlowGraph::new(
        graph.body(),
        graph.span(),
        blocks,
        graph.entry(),
        graph.exit(),
    )
    .map_or(Cow::Borrowed(graph), Cow::Owned)
}

fn apply_block(block: &BasicBlock, checking: &[Checking]) -> BasicBlock {
    let mut accesses = block.accesses.clone();
    for site in block.sites.iter().filter(|s| s.kind == FlowSiteKind::Call) {
        clean_arguments(site, checking, &mut accesses);
    }
    BasicBlock {
        accesses,
        ..block.clone()
    }
}

fn clean_arguments(site: &FlowSite, checking: &[Checking], accesses: &mut Vec<VariableAccess>) {
    for candidate in checking.iter().filter(|c| calls(c.method, site)) {
        for index in candidate.parameters.iter() {
            if let Some(argument) = site.arguments.get(*index) {
                clean_argument(site, *argument, accesses);
            }
        }
    }
}

/// Writes the variable that the argument names clean, right after the last access of the call.
fn clean_argument(site: &FlowSite, argument: Span, accesses: &mut Vec<VariableAccess>) {
    let inside_call = |access: &VariableAccess| {
        contains(site.span, access.span)
            || site
                .arguments
                .iter()
                .any(|part| contains(*part, access.span))
    };
    let last = accesses.iter().rposition(inside_call);
    let read = accesses
        .iter()
        .rfind(|a| a.kind == AccessKind::Read && a.span == argument)
        .cloned();
    let (Some(read), call) = (read, site.span) else {
        return;
    };
    let Ok(past) = Span::new(
        call.end_line(),
        call.end_column(),
        call.end_line(),
        call.end_column(),
        PAST_END,
        PAST_END,
    ) else {
        return;
    };
    let at = last.map_or(0, |index| index + 1);
    accesses.insert(
        at,
        VariableAccess {
            name: read.name,
            kind: AccessKind::Write,
            span: past,
            declaration: read.declaration,
        },
    );
}

/// The positions of the parameters that the method checks on every path that returns.
pub(super) fn checked_parameters(method: &LocalMethod) -> BTreeSet<usize> {
    let parameters = method.parameters();
    if parameters.len() != method.arity {
        return BTreeSet::new();
    }
    parameters
        .iter()
        .enumerate()
        .filter(|(_, parameter)| {
            guard_block(&method.graph, parameter)
                .is_some_and(|guard| !returns_around(&method.graph, guard))
        })
        .map(|(index, _)| index)
        .collect()
}

/// The block of the single check of a parameter that nothing else assigns.
fn guard_block(graph: &ControlFlowGraph, parameter: &str) -> Option<usize> {
    let marks: Vec<(usize, Span)> = graph
        .blocks()
        .iter()
        .flat_map(|block| block.sites.iter().map(move |site| (block.id, site)))
        .filter(|(_, site)| site.name == GUARD && site.qualifier == parameter)
        .map(|(id, site)| (id, site.span))
        .collect();
    let [(block, mark)] = marks[..] else {
        return None;
    };
    assigned_only(graph, parameter, mark).then_some(block)
}

fn assigned_only(graph: &ControlFlowGraph, parameter: &str, mark: Span) -> bool {
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.accesses.iter())
        .all(|a| !(a.kind == AccessKind::Write && a.name == parameter && a.span != mark))
}

/// Whether control can reach the exit without passing the block and without throwing. A throw
/// ends in the exit through an exception edge, so only the other edges to the exit count.
pub(super) fn returns_around(graph: &ControlFlowGraph, guard: usize) -> bool {
    let mut seen = BTreeSet::new();
    let mut pending = vec![graph.entry()];
    while let Some(block) = pending.pop() {
        if block == guard || !seen.insert(block) {
            continue;
        }
        for edge in &graph.blocks()[block].successors {
            if edge.target == graph.exit() && edge.kind != FlowEdgeKind::Exception {
                return true;
            }
            pending.push(edge.target);
        }
    }
    false
}
