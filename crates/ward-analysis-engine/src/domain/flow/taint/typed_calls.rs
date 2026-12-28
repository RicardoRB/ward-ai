//! Lets a method that sets the content type of a response, or its `X-Content-Type-Options`, vouch
//! for the response of its callers, as 0.12.x's `TypedCalls` does. A method *types* a parameter when
//! every path that returns from it passes a call that sets a content type on that parameter, and
//! nothing assigns the parameter. After a call to such a method, the response that the caller
//! passes, when it is a bare local variable, has the same content type sites as if the caller had
//! made the calls itself.

use super::guarded_calls;
use super::local::LocalMethod;
use super::shared::Reused;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AccessKind, BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, Span, ThinList};

/// A method with the content type kinds it sets on each argument position.
pub(super) struct Typing<'a> {
    method: &'a LocalMethod,
    kinds: Cow<'a, BTreeMap<usize, BTreeSet<String>>>,
}

/// The methods of `methods` that set a content type on a parameter; a reached method's kinds are
/// read from `reused`.
pub(super) fn typing<'a>(methods: &'a BTreeMap<String, LocalMethod>, reused: Option<&'a Reused<'a>>) -> Vec<Typing<'a>> {
    methods
        .values()
        .enumerate()
        .map(|(index, method)| {
            let kinds = match reused.and_then(|reused| reused.at[index].map(|at| &reused.facts.typed[at])) {
                Some(kinds) => Cow::Borrowed(&**kinds),
                None => Cow::Owned(typed_parameters(method)),
            };
            Typing { method, kinds }
        })
        .filter(|candidate| !candidate.kinds.is_empty())
        .collect()
}

/// The graph with the content type sites of a typing method after each call to it; the graph
/// itself when no method types a parameter.
pub(super) fn apply<'g>(graph: &'g ControlFlowGraph, typing: &[Typing<'_>]) -> Cow<'g, ControlFlowGraph> {
    if typing.is_empty() {
        return Cow::Borrowed(graph);
    }
    let blocks: Vec<BasicBlock> = graph.blocks().iter().map(|block| apply_block(block, typing)).collect();
    if blocks.as_slice() == graph.blocks() {
        return Cow::Borrowed(graph);
    }
    ControlFlowGraph::new(graph.body(), graph.span(), blocks, graph.entry(), graph.exit()).map_or(Cow::Borrowed(graph), Cow::Owned)
}

fn apply_block(block: &BasicBlock, typing: &[Typing<'_>]) -> BasicBlock {
    let mut sites = block.sites.clone();
    for site in block.sites.iter().filter(|site| site.kind == FlowSiteKind::Call) {
        for candidate in typing.iter().filter(|candidate| guarded_calls::calls(candidate.method, site)) {
            sites.extend(typed(block, site, candidate));
        }
    }
    let mut applied = block.clone();
    applied.sites = sites;
    applied
}

fn typed(block: &BasicBlock, call: &FlowSite, candidate: &Typing<'_>) -> Vec<FlowSite> {
    let mut added = Vec::new();
    for (index, kinds) in candidate.kinds.iter() {
        let Some(name) = call.arguments.get(*index).and_then(|argument| variable(block, *argument)) else {
            continue;
        };
        added.extend(kinds.iter().map(|kind| FlowSite {
            kind: FlowSiteKind::ContentType,
            name: kind.as_str().into(),
            qualifier: name.into(),
            receiver_type: None,
            annotations: ThinList::default(),
            arguments: Box::default(),
            span: call.span,
        }));
    }
    added
}

/// The name of the variable that an argument is, when it is a bare read.
fn variable(block: &BasicBlock, argument: Span) -> Option<&str> {
    block
        .accesses
        .iter()
        .find(|access| access.kind == AccessKind::Read && access.span == argument)
        .map(|access| access.name.as_str())
}

/// The kinds that the method sets on each parameter on every path that returns.
pub(super) fn typed_parameters(method: &LocalMethod) -> BTreeMap<usize, BTreeSet<String>> {
    let parameters = method.parameters();
    if parameters.len() != method.arity {
        return BTreeMap::new();
    }
    parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| (index, kinds(&method.graph, parameter)))
        .filter(|(_, kinds)| !kinds.is_empty())
        .collect()
}

fn kinds(graph: &ControlFlowGraph, parameter: &str) -> BTreeSet<String> {
    let assigned = graph
        .blocks()
        .iter()
        .flat_map(|block| block.accesses.iter())
        .any(|access| access.kind == AccessKind::Write && access.name == parameter);
    if assigned {
        return BTreeSet::new();
    }
    graph
        .blocks()
        .iter()
        .filter(|block| !guarded_calls::returns_around(graph, block.id))
        .flat_map(|block| block.sites.iter())
        .filter(|site| site.kind == FlowSiteKind::ContentType && site.qualifier == parameter)
        .map(|site| site.name.to_string())
        .collect()
}
