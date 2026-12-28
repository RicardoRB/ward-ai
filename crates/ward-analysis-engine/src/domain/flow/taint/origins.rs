//! The taint of every write of a graph: the seeds, then what flows from reads into the writes of
//! the same statement, until nothing changes.

use super::analysis::Origins;
use super::sanitized::{self, split_covers, splits};
use super::spans::{contains, node_containing};
use super::spec::TaintSpec;
use super::carried::{Taint, best};
use super::{seeds, stores, unfollowed};
use crate::domain::flow::{AccessSite, ReachingDefinitions};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AccessKind, BasicBlock, ControlFlowGraph, FlowStep, Span};

const ASSIGNED: &str = "assigned to ";

/// The taint of each tainted write of `graph`.
pub(super) fn of(
    graph: &ControlFlowGraph,
    reaching: &ReachingDefinitions,
    spec: &TaintSpec,
) -> Origins {
    let mut run = Run {
        graph,
        reaching,
        spec,
        tainted: Origins::new(),
        sanitizer_arguments: BTreeMap::new(),
    };
    seeds::seed(graph, spec, &mut run.tainted);
    run.propagate();
    run.tainted
}

struct Run<'a> {
    graph: &'a ControlFlowGraph,
    reaching: &'a ReachingDefinitions,
    spec: &'a TaintSpec,
    tainted: Origins,
    sanitizer_arguments: BTreeMap<usize, Vec<Span>>,
}

impl<'a> Run<'a> {
    fn propagate(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;
            for definition in self.reaching.definitions() {
                let known = self.tainted.get(&definition.key()).cloned();
                let open = known.as_ref().is_none_or(|taint| !taint.proven());
                if open && self.inherit(definition, known.as_ref()) {
                    changed = true;
                }
            }
            changed |= stores::apply(self.graph, self.reaching, self.spec, &mut self.tainted);
        }
    }

    fn inherit(&mut self, definition: &AccessSite, known: Option<&Taint>) -> bool {
        let block = &self.graph.blocks()[definition.block];
        let Some(node) = node_containing(block, definition.access.span) else {
            return false;
        };
        let statement = node.span;
        let mut chosen: Option<Taint> = None;
        for use_ in self.reads_for(block) {
            if self.inherits_from(use_, definition, statement, block) {
                let Some(taint) = self.taint_from(use_, definition, statement) else {
                    continue;
                };
                let next = match chosen.take() {
                    Some(earlier) => Taint::better(earlier, taint),
                    None => taint,
                };
                let proven = next.proven();
                chosen = Some(next);
                if proven {
                    break;
                }
            }
        }
        match chosen {
            Some(taint) if known.is_none() || taint.proven() => {
                self.tainted.insert(definition.key(), taint);
                true
            }
            _ => false,
        }
    }

    /// The reads that a write of `block` can take a value from: those of the block, or any read
    /// when the block holds a split value. Looking at all reads for each write is quadratic.
    fn reads_for(&self, block: &BasicBlock) -> &'a [AccessSite] {
        let reaching = self.reaching;
        if splits(block) { reaching.uses() } else { reaching.uses_in(block.id) }
    }

    fn inherits_from(
        &mut self,
        use_: &AccessSite,
        definition: &AccessSite,
        statement: Span,
        block: &BasicBlock,
    ) -> bool {
        use_.access.kind == AccessKind::Read
            && contains(statement, use_.access.span)
            && (use_.block == definition.block || split_covers(block, use_.access.span))
            && self
                .reaching
                .reaching(use_)
                .any(|reached| self.tainted.contains_key(&reached.key()))
                && !self.is_sanitized(use_)
    }

    fn is_sanitized(&mut self, use_: &AccessSite) -> bool {
        let graph = self.graph;
        let spec = self.spec;
        self.sanitizer_arguments
            .entry(use_.block)
            .or_insert_with(|| sanitized::arguments(&graph.blocks()[use_.block], spec))
            .iter()
            .any(|argument| contains(*argument, use_.access.span))
    }

    fn taint_from(&self, use_: &AccessSite, definition: &AccessSite, statement: Span) -> Option<Taint> {
        let from = best(
            self.reaching
                .reaching(use_)
                .filter_map(|reached| self.tainted.get(&reached.key()).cloned()),
        )?;
        let step = FlowStep {
            span: definition.access.span,
            message: format!("{ASSIGNED}{}", definition.access.name),
            file: None,
        };
        let through = unfollowed::through(
            &self.graph.blocks()[use_.block],
            statement,
            use_.access.span,
        );
        Some(from.extended(step, &through))
    }
}
