//! Where taint starts: the writes that a source site flows into.

use super::analysis::Origins;
use super::entry::TaintEntry;
use super::sanitized::{sanitized, split_covers};
use super::spans::{contains, node_containing, source_of};
use super::spec::TaintSpec;
use super::carried::Taint;
use super::unfollowed;
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, FlowStep, Span,
    VariableAccess,
};

const SOURCE: &str = "source: ";

/// Seeds `tainted` with the writes that the sources of `spec` reach in `graph`.
pub(super) fn seed(graph: &ControlFlowGraph, spec: &TaintSpec, tainted: &mut Origins) {
    for block in graph.blocks() {
        for site in &block.sites {
            seed_site(graph, block, site, spec, tainted);
        }
    }
}

fn seed_site(
    graph: &ControlFlowGraph,
    block: &BasicBlock,
    site: &FlowSite,
    spec: &TaintSpec,
    tainted: &mut Origins,
) {
    let Some(entry) = source_of(site, spec) else {
        return;
    };
    if site.kind == FlowSiteKind::Literal && site.qualifier == "argument" {
        return;
    }
    if site.kind == FlowSiteKind::Parameter {
        seed_parameter(block, site, entry, tainted);
    } else if !sanitized(block, site.span, spec) {
        seed_value(graph, block, site, entry, tainted);
    }
}

fn seed_parameter(block: &BasicBlock, site: &FlowSite, entry: &TaintEntry, tainted: &mut Origins) {
    for (index, access) in block.accesses.iter().enumerate() {
        if access.kind == AccessKind::Parameter && access.name == site.name {
            let step = FlowStep {
                span: site.span,
                message: format!("{SOURCE}{}", entry.name),
                file: None,
            };
            tainted.insert(
                (block.id, index),
                Taint::new(entry.name.clone(), vec![step], &entry.assumptions),
            );
        }
    }
}

fn seed_value(
    graph: &ControlFlowGraph,
    block: &BasicBlock,
    site: &FlowSite,
    entry: &TaintEntry,
    tainted: &mut Origins,
) {
    let own = std::iter::once(block);
    let others = graph.blocks().iter().filter(|other| other.id != block.id);
    let write = own
        .chain(others)
        .find_map(|other| write_in_statement_of(other, site));
    let through = node_containing(block, site.span)
        .map(|node| unfollowed::through(block, node.span, site.span))
        .unwrap_or_default();
    let step = FlowStep {
        span: site.span,
        message: format!("{SOURCE}{}", site.name),
        file: None,
    };
    let taint = Taint::new(site.name.clone(), vec![step], &entry.assumptions).assuming(&through);
    if let Some(definition) = write {
        let merged = match tainted.remove(&definition) {
            Some(known) => Taint::better(known, taint),
            None => taint,
        };
        tainted.insert(definition, merged);
    }
}

fn write_in_statement_of(block: &BasicBlock, site: &FlowSite) -> Option<(usize, usize)> {
    let here = block.sites.contains(site);
    node_containing(block, site.span)
        .filter(|_| here || split_covers(block, site.span))
        .and_then(|node| last_write_before(block, node.span, site.span))
}

fn last_write_before(block: &BasicBlock, statement: Span, before: Span) -> Option<(usize, usize)> {
    block
        .accesses
        .iter()
        .enumerate()
        .rfind(|(_, access)| is_write_before(access, statement, before))
        .map(|(index, _)| (block.id, index))
}

fn is_write_before(access: &VariableAccess, statement: Span, before: Span) -> bool {
    access.kind == AccessKind::Write
        && contains(statement, access.span)
        && access.span.start_offset() < before.start_offset()
}
