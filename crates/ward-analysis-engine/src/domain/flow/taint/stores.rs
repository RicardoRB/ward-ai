//! Values stored into a container (`items.append(x)`, `items[k] = x`) taint the container.

use super::analysis::{Origins, taint_of};
use super::spans::{contains, node_containing};
use super::spec::{Entries, TaintSpec};
use super::carried::Taint;
use crate::domain::flow::{AccessSite, ReachingDefinitions};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, FlowStep, Span,
};

const STORED: &str = "stored into ";
const THIS: &str = "this";

/// Taints the containers that tainted values are stored into; whether anything changed.
pub(super) fn apply(
    graph: &ControlFlowGraph,
    reaching: &ReachingDefinitions,
    spec: &TaintSpec,
    tainted: &mut Origins,
) -> bool {
    let mut changed = false;
    for block in graph.blocks() {
        for site in &block.sites {
            changed |= store(block, site, reaching, spec, tainted);
        }
    }
    changed
}

fn store(
    block: &BasicBlock,
    site: &FlowSite,
    reaching: &ReachingDefinitions,
    spec: &TaintSpec,
    tainted: &mut Origins,
) -> bool {
    if !is_container(&site.qualifier) {
        return false;
    }
    for value in stored(site, spec) {
        if let Some(taint) = taint_of(block, value, reaching, tainted, spec) {
            return taint_container(block, site, &taint, reaching, tainted);
        }
    }
    false
}

/// A plain variable name that is not the receiver itself.
fn is_container(qualifier: &str) -> bool {
    let mut chars = qualifier.chars();
    let starts = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$');
    starts && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$') && qualifier != THIS
}

fn stored(site: &FlowSite, spec: &TaintSpec) -> Vec<Span> {
    match site.kind {
        // A write under a key (`a[key] = value`, arguments value and key) is only a sink.
        FlowSiteKind::MemberWrite if site.arguments.len() == 1 => site.arguments.clone(),
        FlowSiteKind::MemberWrite => Vec::new(),
        FlowSiteKind::Call => spec
            .matching(Entries::Propagators, site)
            .flat_map(|entry| entry.arguments.iter().copied())
            .filter(|index| *index < site.arguments.len())
            .map(|index| site.arguments[index])
            .collect(),
        _ => Vec::new(),
    }
}

fn taint_container(
    block: &BasicBlock,
    site: &FlowSite,
    taint: &Taint,
    reaching: &ReachingDefinitions,
    tainted: &mut Origins,
) -> bool {
    let mut changed = false;
    for use_ in container_reads(block, site, reaching) {
        for definition in reaching.reaching(&use_) {
            changed |= taint_definition(definition, site, taint, tainted);
        }
    }
    changed
}

fn container_reads(
    block: &BasicBlock,
    site: &FlowSite,
    reaching: &ReachingDefinitions,
) -> Vec<AccessSite> {
    let Some(statement) = node_containing(block, site.span) else {
        return Vec::new();
    };
    let reads: Vec<&AccessSite> = reaching
        .uses()
        .iter()
        .filter(|use_| use_.block == block.id)
        .filter(|use_| use_.access.kind == AccessKind::Read)
        .filter(|use_| use_.access.name == site.qualifier)
        .filter(|use_| contains(statement.span, use_.access.span))
        .collect();
    if site.kind == FlowSiteKind::MemberWrite {
        return reads
            .into_iter()
            .filter(|use_| contains(site.span, use_.access.span))
            .cloned()
            .collect();
    }
    reads
        .into_iter()
        .rfind(|use_| use_.access.span.end_offset() <= site.span.start_offset())
        .cloned()
        .into_iter()
        .collect()
}

fn taint_definition(
    definition: &AccessSite,
    site: &FlowSite,
    taint: &Taint,
    tainted: &mut Origins,
) -> bool {
    if tainted
        .get(&definition.key())
        .is_some_and(|known| known.proven() || !taint.proven())
    {
        return false;
    }
    let step = FlowStep {
        span: site.span,
        message: format!("{STORED}{}", site.qualifier),
        file: None,
    };
    tainted.insert(definition.key(), taint.extended(step, &[]));
    true
}
