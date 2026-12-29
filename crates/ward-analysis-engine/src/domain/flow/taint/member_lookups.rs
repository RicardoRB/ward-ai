//! Clean writes after the checks that a membership or a listing vouches for, as 0.12.x's
//! `MemberLookups` and `ListingMarks` do.
//!
//! A method whose result is non-null only when its parameter is a key of a collection (see
//! `member_collections`) says so to its callers: the caller's frontend marks the check that exits
//! when `x` is null, for `x = await f(k)`, with a site named `<null-checked>` (qualifier `k`,
//! annotations the called name and `x`), and `k` is written clean right after the check, as
//! `guarded_calls` does for a check in the callee.
//!
//! A function whose result lists the entries of a directory that start with its one parameter is
//! marked `<prefix-listing>` (qualifier the parameter, annotation the name of the list). A caller
//! that saw the list empty and left, or took the other branch (`<length-checked>`), knows that the
//! key is the start of the name of an entry, which holds no path separator.

use super::guarded_calls;
use super::local::LocalMethod;
use super::member_collections;
use super::spec::TaintSpec;
use crate::domain::flow::RelatedGraphs;
use std::borrow::Cow;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AccessKind, BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, VariableAccess, FlowName};

/// The name of the site that marks a return of a body.
pub(super) const RETURNED: &str = "<returned>";

/// The name of the site that marks a null check of the result of a call.
const NULL_CHECKED: &str = "<null-checked>";

/// The name of the site that marks a function that lists the entries starting with its parameter.
const PREFIX_LISTING: &str = "<prefix-listing>";

/// The name of the site that marks the check that the list of a call result is empty.
const LENGTH_CHECKED: &str = "<length-checked>";

/// What decides, once per method, whether it proves a membership.
pub(super) struct Lookups<'a> {
    methods: &'a BTreeMap<String, LocalMethod>,
    own: &'a [ControlFlowGraph],
    related: &'a RelatedGraphs,
    /// Every graph of the file and of the files around it, copied once a membership must be proved.
    universe: OnceLock<Vec<ControlFlowGraph>>,
    spec: &'a TaintSpec,
    proved: Mutex<BTreeMap<String, bool>>,
    active: bool,
}

impl<'a> Lookups<'a> {
    /// The lookups of a file; inactive, so the identity, when no body has a check to vouch for.
    pub(super) fn over(
        methods: &'a BTreeMap<String, LocalMethod>,
        own: &'a [ControlFlowGraph],
        related: &'a RelatedGraphs,
        spec: &'a TaintSpec,
    ) -> Self {
        let active = own.iter().any(marked) || methods.values().any(|method| marked(&method.graph));
        Self { methods, own, related, universe: OnceLock::new(), spec, proved: Mutex::new(BTreeMap::new()), active }
    }

    /// The graph with a clean write at the start of each block for each check a method vouches for.
    pub(super) fn apply<'g>(&self, graph: &'g ControlFlowGraph) -> Cow<'g, ControlFlowGraph> {
        if !self.active {
            return Cow::Borrowed(graph);
        }
        let blocks: Vec<BasicBlock> = graph.blocks().iter().map(|block| self.rewritten(graph, block)).collect();
        if blocks.as_slice() == graph.blocks() {
            return Cow::Borrowed(graph);
        }
        ControlFlowGraph::new(graph.body(), graph.span(), blocks, graph.entry(), graph.exit()).map_or(Cow::Borrowed(graph), Cow::Owned)
    }

    fn rewritten(&self, graph: &ControlFlowGraph, block: &BasicBlock) -> BasicBlock {
        let mut accesses = block.accesses.clone();
        for site in &block.sites {
            let write = match site.name.as_str() {
                NULL_CHECKED => clean(graph, site, self.methods, |method| self.proves(method)),
                LENGTH_CHECKED => {
                    let list = site.annotations.get(2).map_or("", FlowName::as_str);
                    clean(graph, site, self.methods, |method| vouches(method, list))
                }
                _ => None,
            };
            if let Some(write) = write {
                accesses.insert(0, write);
            }
        }
        let mut rewritten = block.clone();
        rewritten.accesses = accesses;
        rewritten
    }

    fn proves(&self, method: &LocalMethod) -> bool {
        let key = method.key();
        if let Some(&known) = self.proved.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
            return known;
        }
        let universe = self.universe.get_or_init(|| self.own.iter().chain(self.related.iter()).cloned().collect());
        let holds = member_collections::holds(method, self.methods, universe, self.spec);
        self.proved.lock().unwrap_or_else(PoisonError::into_inner).insert(key, holds);
        holds
    }
}

/// Whether a graph has a null check that the files that depend on it may be needed to prove, as
/// 0.12.x's `MemberVouching.mayVouch` decides it.
#[must_use]
pub fn may_vouch(graphs: &[ControlFlowGraph]) -> bool {
    graphs.iter().flat_map(|graph| graph.blocks().iter()).flat_map(|block| block.sites.iter()).any(|site| site.name == NULL_CHECKED)
}

/// Whether a graph of `graphs` has a check that a membership or a listing may vouch for: its
/// proof reads whole bodies of the files around.
pub(super) fn reads_whole_bodies(graphs: &[ControlFlowGraph]) -> bool {
    graphs.iter().any(marked)
}

/// Whether a graph has a check that a membership or a listing may vouch for.
fn marked(graph: &ControlFlowGraph) -> bool {
    graph.blocks().iter().flat_map(|block| block.sites.iter()).any(|site| site.name == NULL_CHECKED || site.name == LENGTH_CHECKED)
}

/// Whether the method lists the entries that start with its parameter in the list `list`.
fn vouches(method: &LocalMethod, list: &str) -> bool {
    let parameters = method.parameters();
    method.arity == 1
        && method.graph.blocks().iter().flat_map(|block| block.sites.iter()).any(|site| {
            site.name == PREFIX_LISTING
                && site.annotations.iter().any(|annotation| annotation == list)
                && parameters.iter().any(|parameter| *parameter == site.qualifier)
                && assignments(&method.graph, &site.qualifier) == 1
        })
}

/// The clean write for the key of a check, when the key and the result are assigned once and every
/// call of the checked name with the key reaches a method that `proved` accepts.
fn clean(
    graph: &ControlFlowGraph,
    check: &FlowSite,
    methods: &BTreeMap<String, LocalMethod>,
    proved: impl Fn(&LocalMethod) -> bool,
) -> Option<VariableAccess> {
    let key = &check.qualifier;
    let callee = check.annotations.first()?;
    let result = check.annotations.get(1)?;
    let reads: Vec<&VariableAccess> = graph
        .blocks()
        .iter()
        .flat_map(|block| block.accesses.iter())
        .filter(|access| access.kind == AccessKind::Read && &access.name == key)
        .collect();
    let calls: Vec<&FlowSite> = graph
        .blocks()
        .iter()
        .flat_map(|block| block.sites.iter())
        .filter(|site| site.kind == FlowSiteKind::Call && &site.name == callee && site.arguments.len() == 1)
        .filter(|site| reads.iter().any(|read| read.span == site.arguments[0]))
        .collect();
    let reaches = |call: &&FlowSite| {
        let reached: Vec<&LocalMethod> = methods.values().filter(|method| guarded_calls::calls(method, call)).collect();
        !reached.is_empty() && reached.iter().all(|method| proved(method))
    };
    let first = calls.first()?;
    if assignments(graph, key) != 1 || assignments(graph, result) != 1 || !calls.iter().all(reaches) {
        return None;
    }
    let argument = first.arguments[0];
    reads.iter().find(|read| read.span == argument).map(|read| VariableAccess {
        name: key.clone(),
        kind: AccessKind::Write,
        span: check.span,
        declaration: read.declaration,
    })
}

/// The number of places that give the variable a value: its writes and its parameter entry.
pub(super) fn assignments(graph: &ControlFlowGraph, name: &str) -> usize {
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.accesses.iter())
        .filter(|access| access.name == name && matches!(access.kind, AccessKind::Write | AccessKind::Parameter))
        .count()
}
