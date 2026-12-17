//! A sink argument: the span, and the parts of it that are clean. Reads and sources inside a clean
//! part, a sanitizer argument or an unrelated block do not taint it.

use super::analysis::Origins;
use super::entry::TaintEntry;
use super::sanitized;
use super::spans::{contains, source_of};
use super::spec::TaintSpec;
use super::carried::{Taint, best};
use crate::domain::flow::ReachingDefinitions;
use std::collections::{BTreeSet, VecDeque};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, FlowStep, Span,
};

const JSON: &str = "json";
const PLAIN: &str = "plain";
const NOSNIFF: &str = "nosniff";
const OTHER: &str = "other";
const STRUCTURED: &str = "<structured>";
const ROOTED: &str = "<rooted>";
const FIXED_PATH: &str = "<fixed-path>";

/// The argument of a sink in `block`, with the spans inside it that cannot carry taint.
pub(super) struct GuardedArgument<'a> {
    block: &'a BasicBlock,
    span: Span,
    clean: Vec<Span>,
}

impl<'a> GuardedArgument<'a> {
    /// An argument with no clean part.
    pub(super) fn plain(block: &'a BasicBlock, span: Span) -> Self {
        Self {
            block,
            span,
            clean: Vec::new(),
        }
    }

    /// The argument at `span` of `sink`, with the parts that the sink entry exempts.
    pub(super) fn of(
        graph: &ControlFlowGraph,
        block: &'a BasicBlock,
        sink: &FlowSite,
        span: Span,
        entry: &TaintEntry,
    ) -> Self {
        if entry.safe_when_structured() && structured_json(graph, block, sink, span) {
            return Self { block, span, clean: vec![span] };
        }
        if entry.safe_when_fixed_path() && has_fixed_path(block, span) {
            return Self { block, span, clean: vec![span] };
        }
        if entry.safe_when_rooted() && has_root_option(block, sink) {
            return Self { block, span, clean: vec![span] };
        }
        if entry.safe_in_plain_response() && typed_plain(graph, block, sink) {
            return Self { block, span, clean: vec![span] };
        }
        if entry.safe_in_text_response() && typed_text(graph, block, sink) {
            return Self { block, span, clean: vec![span] };
        }
        if !entry.text_calls.is_empty() {
            let clean = other_calls(block, span, &entry.text_calls);
            return Self { block, span, clean };
        }
        if entry.except_calls.is_empty() || !typed_before(graph, block, sink, JSON) {
            return Self::plain(block, span);
        }
        let longest = block
            .sites
            .iter()
            .filter(|site| contains(span, site.span))
            .filter(|site| site.span.start_offset() == span.start_offset())
            .max_by_key(|site| site.span.end_offset());
        let clean = longest
            .filter(|site| entry.exempts(site))
            .map(|site| site.arguments.clone())
            .unwrap_or_default();
        Self { block, span, clean }
    }

    fn is_clean(&self, inner: Span) -> bool {
        self.clean.iter().any(|part| contains(*part, inner))
    }

    /// The taint that reaches the argument: a source written in it, or a tainted read.
    pub(super) fn taint(
        &self,
        reaching: &ReachingDefinitions,
        origins: &Origins,
        spec: &TaintSpec,
    ) -> Option<Taint> {
        let sanitizers = sanitized::arguments(self.block, spec);
        let cleaned = |span: Span| sanitizers.iter().any(|argument| contains(*argument, span));
        let direct = self.direct_source(spec, &cleaned);
        if direct.as_ref().is_some_and(Taint::proven) {
            return direct;
        }
        let read = self.read_taint(reaching, origins, &cleaned);
        match (direct, read) {
            (Some(direct), Some(read)) => Some(Taint::better(direct, read)),
            (direct, read) => direct.or(read),
        }
    }

    fn direct_source(&self, spec: &TaintSpec, cleaned: &impl Fn(Span) -> bool) -> Option<Taint> {
        best(
            self.block
                .sites
                .iter()
                .filter_map(|site| self.direct_entry(site, spec, cleaned).map(|e| (site, e)))
                .map(|(site, entry)| self.source_taint(site, entry)),
        )
    }

    fn source_taint(&self, site: &FlowSite, entry: &TaintEntry) -> Taint {
        let step = FlowStep {
            span: site.span,
            message: format!("source: {}", site.name),
            file: None,
        };
        Taint::new(site.name.clone(), vec![step], &entry.assumptions).assuming(
            &super::unfollowed::through(self.block, self.span, site.span),
        )
    }

    fn direct_entry<'s>(
        &self,
        site: &FlowSite,
        spec: &'s TaintSpec,
        cleaned: &impl Fn(Span) -> bool,
    ) -> Option<&'s TaintEntry> {
        let skipped = !contains(self.span, site.span)
            || self.is_clean(site.span)
            || site.kind == FlowSiteKind::Parameter
            || (site.kind == FlowSiteKind::Literal && site.span != self.span)
            || cleaned(site.span);
        if skipped {
            None
        } else {
            source_of(site, spec)
        }
    }

    fn read_taint(
        &self,
        reaching: &ReachingDefinitions,
        origins: &Origins,
        cleaned: &impl Fn(Span) -> bool,
    ) -> Option<Taint> {
        best(
            reaching
                .uses()
                .iter()
                .filter(|use_| {
                    let read = use_.access.span;
                    use_.block == self.block.id
                        && use_.access.kind == AccessKind::Read
                        && !self.is_clean(read)
                        && contains(self.span, read)
                        && !cleaned(read)
                })
                .filter_map(|use_| {
                    let read = use_.access.span;
                    best(
                        reaching
                            .reaching(use_)
                            .iter()
                            .filter_map(|definition| origins.get(&definition.key()).cloned()),
                    )
                    .map(|found| {
                        found.assuming(&super::unfollowed::through(self.block, self.span, read))
                    })
                }),
        )
    }
}

fn other_calls(block: &BasicBlock, span: Span, text_calls: &[String]) -> Vec<Span> {
    block
        .sites
        .iter()
        .filter(|site| site.kind == FlowSiteKind::Call)
        .filter(|site| contains(span, site.span))
        .filter(|site| !text_calls.contains(&site.name))
        .flat_map(|site| std::iter::once(site.span).chain(site.arguments.iter().copied()))
        .collect()
}

/// Whether the argument at `span` is an object or array literal that the response serialises as
/// JSON: no other content type is set on the response in the function.
fn structured_json(graph: &ControlFlowGraph, block: &BasicBlock, sink: &FlowSite, span: Span) -> bool {
    block.sites.iter().any(|site| site.kind == FlowSiteKind::Literal && site.name == STRUCTURED && site.span == span)
        && !graph.blocks().iter().flat_map(|other| other.sites.iter()).any(|site| {
            site.kind == FlowSiteKind::ContentType && site.qualifier == sink.qualifier && (site.name == OTHER || site.name == PLAIN)
        })
}

/// Whether the argument at `span` is a string that starts with a fixed path.
fn has_fixed_path(block: &BasicBlock, span: Span) -> bool {
    block.sites.iter().any(|site| site.kind == FlowSiteKind::Literal && site.name == FIXED_PATH && site.span == span)
}

/// Whether an argument of `sink` is an object literal with a `root` option.
fn has_root_option(block: &BasicBlock, sink: &FlowSite) -> bool {
    block
        .sites
        .iter()
        .any(|site| site.kind == FlowSiteKind::Literal && site.name == ROOTED && sink.arguments.contains(&site.span))
}

/// A response typed text/plain before the sink, with no other type set on it in the function. The
/// type may be set in the chain that holds the sink: `res.type('text/plain').send(value)`.
fn typed_plain(graph: &ControlFlowGraph, block: &BasicBlock, sink: &FlowSite) -> bool {
    let typed = |site: &FlowSite| {
        site.kind == FlowSiteKind::ContentType
            && (site.qualifier == sink.qualifier
                || sink.qualifier.starts_with(&format!("{}.", site.qualifier)) && contains(sink.span, site.span))
    };
    let sites = || graph.blocks().iter().flat_map(|other| other.sites.iter()).filter(|site| typed(site));
    let before = graph.blocks().iter().any(|other| {
        other.sites.iter().filter(|site| typed(site) && site.name == PLAIN).any(|site| {
            if other.id == block.id {
                site.span.start_offset() < sink.span.start_offset() || site.span != sink.span && contains(sink.span, site.span)
            } else {
                passes(graph, other.id, block.id)
            }
        })
    });
    before && !sites().any(|site| site.name == OTHER || site.name == JSON)
}

fn typed_text(graph: &ControlFlowGraph, block: &BasicBlock, sink: &FlowSite) -> bool {
    let other_type = graph
        .blocks()
        .iter()
        .flat_map(|other| other.sites.iter())
        .any(|site| {
            site.kind == FlowSiteKind::ContentType
                && site.qualifier == sink.qualifier
                && (site.name == OTHER || site.name == JSON)
        });
    !other_type && typed_before(graph, block, sink, PLAIN) && typed_before(graph, block, sink, NOSNIFF)
}

fn typed_before(graph: &ControlFlowGraph, block: &BasicBlock, sink: &FlowSite, kind: &str) -> bool {
    graph.blocks().iter().any(|other| {
        other.sites.iter().any(|site| {
            site.kind == FlowSiteKind::ContentType
                && site.name == kind
                && site.qualifier == sink.qualifier
                && if other.id == block.id {
                    site.span.start_offset() < sink.span.start_offset()
                } else {
                    passes(graph, other.id, block.id)
                }
        })
    })
}

/// Whether every path from the entry to `target` passes through `through`.
fn passes(graph: &ControlFlowGraph, through: usize, target: usize) -> bool {
    if through == graph.entry() {
        return true;
    }
    let mut seen = BTreeSet::from([graph.entry()]);
    let mut work = VecDeque::from([graph.entry()]);
    while let Some(current) = work.pop_front() {
        if current == target {
            return false;
        }
        for edge in &graph.blocks()[current].successors {
            if edge.target != through && seen.insert(edge.target) {
                work.push_back(edge.target);
            }
        }
    }
    true
}
