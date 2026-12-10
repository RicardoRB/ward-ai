//! The text form of a control-flow graph, which the golden tests compare with the Java one.

use super::flow::{AccessKind, FlowEdgeKind, FlowSite, FlowSiteKind};
use super::flow_graph::{BasicBlock, ControlFlowGraph};

const fn access_code(kind: AccessKind) -> &'static str {
    match kind {
        AccessKind::Declare => "d",
        AccessKind::Write => "w",
        AccessKind::Parameter => "p",
        AccessKind::Read => "r",
        AccessKind::Capture => "c",
    }
}

const fn site_code(kind: FlowSiteKind) -> &'static str {
    match kind {
        FlowSiteKind::Call => "call",
        FlowSiteKind::MemberRead => "member",
        FlowSiteKind::MemberWrite => "write",
        FlowSiteKind::Parameter => "param",
        FlowSiteKind::StringBuild => "string",
        FlowSiteKind::Literal => "literal",
        FlowSiteKind::QueryPart => "query",
        FlowSiteKind::ContentType => "content-type",
        FlowSiteKind::Validated => "validated",
    }
}

/// One line per block, then its variable accesses and its sites, as `ControlFlowDump.render`.
#[must_use]
pub fn render(graph: &ControlFlowGraph) -> String {
    let mut out = format!("graph {}\n", graph.body());
    for block in graph.blocks() {
        out.push_str(&format!("B{} {}", block.id, tag(graph, block)));
        if !block.successors.is_empty() {
            out.push_str(" -> ");
            out.push_str(&successors(block));
        }
        out.push('\n');
        out.push_str(&accesses(block));
        out.push_str(&sites(block));
    }
    out
}

fn sites(block: &BasicBlock) -> String {
    block.sites.iter().map(site_line).collect()
}

fn site_line(site: &FlowSite) -> String {
    let mut line = format!("  s:{} {}", site_code(site.kind), site.name);
    if !site.qualifier.is_empty() {
        line.push('@');
        line.push_str(&site.qualifier);
    }
    if let Some(receiver) = &site.receiver_type {
        line.push(':');
        line.push_str(receiver);
    }
    if !site.annotations.is_empty() {
        line.push_str(" @");
        line.push_str(&site.annotations.join(" @"));
    }
    format!("{line}({})\n", site.arguments.len())
}

fn accesses(block: &BasicBlock) -> String {
    if block.accesses.is_empty() {
        return String::new();
    }
    let items: Vec<String> = block
        .accesses
        .iter()
        .map(|access| format!("{}:{}", access_code(access.kind), access.name))
        .collect();
    format!("  {}\n", items.join(" "))
}

fn tag(graph: &ControlFlowGraph, block: &BasicBlock) -> String {
    if !block.nodes.is_empty() {
        let nodes: Vec<String> = block
            .nodes
            .iter()
            .map(|node| format!("{}@{}", node.kind, node.span.start_line()))
            .collect();
        return format!("[{}]", nodes.join(", "));
    }
    if block.id == graph.entry() {
        return "[entry]".to_owned();
    }
    if block.id == graph.exit() { "[exit]" } else { "[empty]" }.to_owned()
}

fn successors(block: &BasicBlock) -> String {
    let edges: Vec<String> = block
        .successors
        .iter()
        .map(|edge| match edge.kind {
            FlowEdgeKind::Normal => format!("B{}", edge.target),
            other => format!("B{}:{}", edge.target, other.name()),
        })
        .collect();
    edges.join(" ")
}
