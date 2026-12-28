//! Reports each write of a local variable or parameter whose value no read can observe, with the
//! meaning of PMD's `UnusedAssignment`. A write is reported when a later write can replace it, so
//! an initializer or incoming parameter value that nothing overwrites is left alone. A plain
//! assignment is always reported. A name that starts with `_`, `ignored` or `unused` is exempt.
//! A variable that a nested body captures is never reported.

use super::rule_check::RuleCheck;
use crate::domain::views::UnitViews;
use super::walk::visits;
use crate::domain::flow::{AccessSite, DefinitionSet, ReachingDefinitions};
use crate::domain::rule::RuleMatch;
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{
    AccessKind, ControlFlowGraph, SourceUnit, Span, SyntaxNode, VariableAccess,
};

/// The `finally` clause of a `try`, as the JVM and the TypeScript grammars name it.
const FINALLY_CLAUSES: [&str; 2] = ["finallyBlock", "finallyProduction"];
const TRY_STATEMENT: &str = "tryStatement";
const TRY_BLOCK: &str = "block";
const CATCH_CLAUSE: &str = "catchProduction";
const NAME: &str = "{value}";
const EXEMPT_PREFIXES: [&str; 3] = ["_", "ignored", "unused"];

/// The check; `{value}` in the message stands for the variable name.
#[derive(Debug, Clone)]
pub struct UnusedAssignmentCheck {
    message: String,
}

impl UnusedAssignmentCheck {
    /// A check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// The unused writes of `flow`, in source order.
    #[must_use]
    pub fn found(&self, root: &SyntaxNode, graphs: &[ControlFlowGraph]) -> Vec<RuleMatch> {
        let finallies = finally_clauses(root);
        let handlers = try_handlers(root);
        let mut found: Vec<RuleMatch> = graphs
            .iter()
            .flat_map(|graph| self.unused(graph, &finallies, &handlers))
            .collect();
        found.sort_by_key(|hit| hit.span.map_or(0, |span| span.start_offset()));
        found
    }

    fn unused(&self, graph: &ControlFlowGraph, finallies: &[Finally], handlers: &[Handler]) -> Vec<RuleMatch> {
        let reaching = ReachingDefinitions::observed(graph);
        let captured = declarations_with(graph, AccessKind::Capture, |_| true);
        let reads = reads_of(graph);
        let used = reaching.reaching_any(reaching.uses());
        let finallies = read_finallies(&reaching, finallies, &reads);
        let handlers = read_handlers(handlers, &reads);
        reaching
            .definitions()
            .iter()
            .filter(|definition| !reaching.holds(&used, definition))
            .filter(|definition| !captured.contains(&definition.access.declaration))
            .filter(|definition| !held_by_finally(&reaching, definition, &finallies))
            .filter(|definition| !held_by_handler(definition, &handlers))
            .filter(|definition| reportable(definition, &reaching))
            .map(|definition| {
                let access = &definition.access;
                RuleMatch::at(access.span, self.message.replace(NAME, &access.name))
            })
            .collect()
    }
}

impl RuleCheck for UnusedAssignmentCheck {
    /// Finds nothing: without the graphs of the unit the check has nothing to read.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        views
            .flow
            .as_ref()
            .map_or_else(Vec::new, |flow| self.found(root, &flow.graphs))
    }
}

/// An initializer and a parameter's incoming value are findings only when a later write replaces
/// them, a plain assignment always; neither is one when its name is exempt.
fn reportable(definition: &AccessSite, reaching: &ReachingDefinitions) -> bool {
    let access = &definition.access;
    !exempt(&access.name) && (reaching.overwritten(definition) || is_assignment(access))
}

fn is_assignment(access: &VariableAccess) -> bool {
    access.kind == AccessKind::Write && access.span != access.declaration
}

fn exempt(name: &str) -> bool {
    EXEMPT_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// A `finally` clause, and the part of its `try` statement that runs before it.
struct Finally {
    start: usize,
    clause: Span,
}

impl Finally {
    fn follows(&self, span: Span) -> bool {
        self.start <= span.start_offset() && span.end_offset() <= self.clause.start_offset()
    }
}

fn finally_clauses(root: &SyntaxNode) -> Vec<Finally> {
    visits(root, &|kind| FINALLY_CLAUSES.contains(&kind))
        .iter()
        .filter_map(|visit| {
            let start = visit.ancestors.last()?.span.start_offset();
            Some(Finally { start, clause: visit.node.span })
        })
        .collect()
}

/// A `try` body and the `catch` clause that handles what it throws.
struct Handler {
    body: Span,
    catch: Span,
}

/// The `try` bodies that have a `catch` clause.
fn try_handlers(root: &SyntaxNode) -> Vec<Handler> {
    visits(root, &|kind| kind == TRY_STATEMENT)
        .iter()
        .filter_map(|visit| {
            let parts = &visit.node.children;
            let body = parts.iter().find(|part| part.kind == TRY_BLOCK)?;
            let catch = parts.iter().find(|part| part.kind == CATCH_CLAUSE)?;
            Some(Handler { body: body.span, catch: catch.span })
        })
        .collect()
}

/// The declaration and the span of each read of the graph.
fn reads_of(graph: &ControlFlowGraph) -> Vec<(Span, Span)> {
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.accesses.iter())
        .filter(|access| access.kind == AccessKind::Read)
        .map(|access| (access.declaration, access.span))
        .collect()
}

/// Where each variable is declared that has an access of `kind` whose span passes `keep`.
fn declarations_with(
    graph: &ControlFlowGraph,
    kind: AccessKind,
    keep: impl Fn(Span) -> bool,
) -> HashSet<Span> {
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.accesses.iter())
        .filter(|access| access.kind == kind && keep(access.span))
        .map(|access| access.declaration)
        .collect()
}

/// A `try` body, and the variables of the graph that its `catch` clause reads.
struct ReadHandler {
    body: Span,
    read: HashSet<Span>,
}

fn read_handlers(handlers: &[Handler], reads: &[(Span, Span)]) -> Vec<ReadHandler> {
    handlers
        .iter()
        .map(|handler| ReadHandler { body: handler.body, read: read_within(reads, handler.catch) })
        .filter(|handler| !handler.read.is_empty())
        .collect()
}

/// The declarations of the reads that are in `part`.
fn read_within(reads: &[(Span, Span)], part: Span) -> HashSet<Span> {
    reads
        .iter()
        .filter(|(_, at)| inside(part, *at))
        .map(|(declaration, _)| *declaration)
        .collect()
}

/// The graph has an exception edge only from the end of a block, so a write in a `try` body that a
/// later write of the block replaces looks unread even when the `catch` clause reads the variable
/// after the call that threw: a write in a `try` body of a variable that its `catch` clause reads is kept.
fn held_by_handler(definition: &AccessSite, handlers: &[ReadHandler]) -> bool {
    let access = &definition.access;
    handlers
        .iter()
        .any(|handler| inside(handler.body, access.span) && handler.read.contains(&access.declaration))
}

/// A `finally` clause, the variables of the graph that it reads and the writes that reach a write
/// of the `try` or `catch` block before it.
struct ReadFinally<'a> {
    finally: &'a Finally,
    read: HashSet<Span>,
    reach_later: DefinitionSet,
}

fn read_finallies<'a>(
    reaching: &ReachingDefinitions,
    finallies: &'a [Finally],
    reads: &[(Span, Span)],
) -> Vec<ReadFinally<'a>> {
    finallies
        .iter()
        .map(|finally| (finally, read_within(reads, finally.clause)))
        .filter(|(_, read)| !read.is_empty())
        .map(|(finally, read)| {
            let later = reaching.definitions().iter().filter(|later| finally.follows(later.access.span));
            ReadFinally { finally, read, reach_later: reaching.reaching_any(later) }
        })
        .collect()
}

/// The graph has an exception edge to the `finally` clause only from the end of a block, so a value
/// that the clause reads is kept when an exception can still leave the `try` with it: the write is in
/// the `try` or `catch` block, or it reaches a write there, which may throw before it assigns.
fn held_by_finally(reaching: &ReachingDefinitions, definition: &AccessSite, finallies: &[ReadFinally]) -> bool {
    let access = &definition.access;
    finallies.iter().any(|read| {
        read.read.contains(&access.declaration)
            && (read.finally.follows(access.span) || reaching.holds(&read.reach_later, definition))
    })
}

fn inside(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

#[cfg(test)]
mod tests {
    use super::{CATCH_CLAUSE, TRY_BLOCK, TRY_STATEMENT, UnusedAssignmentCheck};
    use ward_analysis_api::domain::ir::{
        AccessKind, BasicBlock, ControlFlowGraph, FlowEdge, FlowEdgeKind, Span, SyntaxNode, VariableAccess,
    };

    /// A span of line 1 over the offsets `start..end`.
    fn at(start: usize, end: usize) -> Span {
        Span::new(1, start + 1, 1, end, start, end).expect("span")
    }

    fn node(kind: &'static str, span: Span, children: Vec<SyntaxNode>) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind, span);
        children.into_iter().for_each(|child| node.children.push(child));
        node
    }

    fn access(name: &str, kind: AccessKind, span: Span, declaration: Span) -> VariableAccess {
        VariableAccess { name: name.to_owned(), kind, span, declaration }
    }

    fn edge(target: usize) -> FlowEdge {
        FlowEdge { target, kind: FlowEdgeKind::Normal }
    }

    /// `x` and `y` are each written twice in the `try` body (offsets 6..30); the `catch` clause
    /// (31..50) reads `x`, and only the code after the statement reads `y`.
    fn found() -> Vec<(usize, String)> {
        let x = at(0, 1);
        let y = at(1, 2);
        let tree = node(
            "file",
            at(0, 60),
            vec![node(
                TRY_STATEMENT,
                at(2, 50),
                vec![
                    SyntaxNode::leaf("TOKEN", at(2, 5)),
                    SyntaxNode::leaf(TRY_BLOCK, at(6, 30)),
                    SyntaxNode::leaf(CATCH_CLAUSE, at(31, 50)),
                ],
            )],
        );
        let mut body = BasicBlock::plain(1, vec![], vec![edge(2)]);
        body.accesses = vec![
            access("x", AccessKind::Write, at(7, 8), x),
            access("y", AccessKind::Write, at(9, 10), y),
            access("x", AccessKind::Write, at(11, 12), x),
            access("y", AccessKind::Write, at(13, 14), y),
            access("x", AccessKind::Read, at(35, 36), x),
            access("y", AccessKind::Read, at(51, 52), y),
        ];
        let blocks = vec![BasicBlock::plain(0, vec![], vec![edge(1)]), body, BasicBlock::plain(2, vec![], vec![])];
        let graph = ControlFlowGraph::new("run", at(0, 60), blocks, 0, 2).expect("graph");
        UnusedAssignmentCheck::new("{value} unused".to_owned())
            .found(&tree, &[graph])
            .into_iter()
            .map(|hit| (hit.span.expect("span").start_offset(), hit.message))
            .collect()
    }

    #[test]
    fn a_write_in_a_try_body_is_kept_when_its_catch_clause_reads_the_variable_and_reported_otherwise() {
        assert_eq!(found(), [(9, "y unused".to_owned())]);
    }
}
