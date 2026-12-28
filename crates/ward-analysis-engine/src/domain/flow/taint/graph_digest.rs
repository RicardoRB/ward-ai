//! The digest of the graphs of one file without their places (#1395). It holds everything a reader
//! of a related file can read of a graph, with each offset written as its rank among all offsets of
//! the file's graphs: a reader compares the places of one file only by order, equality and
//! containment, which the ranks keep, and reads lines and columns only of its own file's sinks. An
//! edit that only moves code (a comment, an indentation) so keeps the digest. The span of a graph
//! itself is written as what the graph holds spans: a reader reads it only to tell the graphs of
//! one run apart, and a module graph may start above its first statement. A declaration that is in
//! no file ([`Span::NOWHERE`]) is written as such, not as the start of the text.
//!
//! The place a frontend writes into a name is left out or ranked too: `<anonymous>@line:column` and
//! `<lambda>@line:column` lose their line and column (the order of the graphs still tells two apart),
//! a Rust `closure@offset` and a Kotlin `$value@offset` take the rank of their offset, and the C#
//! `ward:receiver:` annotation keeps the ranks of its two offsets.

use std::borrow::Cow;
use std::cell::OnceCell;
use std::hash::{Hash, Hasher};
use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowSite, Span, SyntaxNode, VariableAccess};

use super::member_lookup;

/// What the body name of a Rust closure writes before its offset.
const CLOSURE: &str = "closure@";

/// The digest of some bytes, such as their SHA-256 as hexadecimal: the application layer gives it,
/// as the domain uses no other layer.
pub type BytesDigest = fn(&[u8]) -> String;

/// The bytes that values write through [`Hash`], to digest them at once.
#[derive(Default)]
struct Bytes(Vec<u8>);

impl Hasher for Bytes {
    fn finish(&self) -> u64 {
        self.0.len() as u64
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// The digests of the graphs of one file, each computed at most once.
pub(super) struct GraphDigests<'g> {
    digest_of: BytesDigest,
    graphs: &'g [ControlFlowGraph],
    ranks: OnceCell<Ranks>,
    digests: Vec<OnceCell<String>>,
}

impl<'g> GraphDigests<'g> {
    /// The digests of `graphs`, the graphs of one file; nothing is computed until one is asked for.
    pub(super) fn of(graphs: &'g [ControlFlowGraph], digest_of: BytesDigest) -> Self {
        Self { digest_of, graphs, ranks: OnceCell::new(), digests: graphs.iter().map(|_| OnceCell::new()).collect() }
    }

    /// The digest of the graph at `at`.
    pub(super) fn digest(&self, at: usize) -> &str {
        self.digests[at].get_or_init(|| {
            let ranks = self.ranks.get_or_init(|| Ranks::of(self.graphs));
            let mut writer = Writer { ranks: Some(ranks), bytes: Bytes::default() };
            writer.graph(&self.graphs[at]);
            (self.digest_of)(&writer.bytes.0)
        })
    }

    /// The digest of every graph of the file, in their order.
    pub(super) fn all(&self) -> String {
        let mut bytes = Bytes::default();
        (0..self.graphs.len()).for_each(|at| self.digest(at).hash(&mut bytes));
        (self.digest_of)(&bytes.0)
    }
}

/// The offsets that the graphs of a file name, sorted: an offset is written as its index.
struct Ranks(Vec<usize>);

impl Ranks {
    fn of(graphs: &[ControlFlowGraph]) -> Self {
        let mut offsets = Vec::new();
        for graph in graphs {
            let (start, end) = extent(graph);
            offsets.extend([start, end]);
            offsets.extend(offset_in(graph.body()).map(|(_, offset, _)| offset));
            graph.blocks().iter().for_each(|block| block_offsets(&mut offsets, block));
        }
        offsets.sort_unstable();
        offsets.dedup();
        Self(offsets)
    }

    /// The index of `offset`, which [`Self::of`] collected.
    fn rank(&self, offset: usize) -> usize {
        self.0.binary_search(&offset).unwrap_or_else(|at| at)
    }
}

fn push(offsets: &mut Vec<usize>, span: Span) {
    if span != Span::NOWHERE {
        offsets.extend([span.start_offset(), span.end_offset()]);
    }
}

/// The offsets from the first to the last that `graph` holds, else those of its span.
fn extent(graph: &ControlFlowGraph) -> (usize, usize) {
    let spans = graph.blocks().iter().flat_map(|block| {
        let nodes = block.nodes.iter().map(|node| node.span);
        nodes.chain(block.accesses.iter().map(|access| access.span)).chain(block.sites.iter().map(|site| site.span))
    });
    spans
        .filter(|span| *span != Span::NOWHERE)
        .map(|span| (span.start_offset(), span.end_offset()))
        .reduce(|(start, end), (next_start, next_end)| (start.min(next_start), end.max(next_end)))
        .unwrap_or_else(|| (graph.span().start_offset(), graph.span().end_offset()))
}

fn block_offsets(offsets: &mut Vec<usize>, block: &BasicBlock) {
    block.nodes.iter().for_each(|node| node_offsets(offsets, node));
    for access in &block.accesses {
        push(offsets, access.span);
        push(offsets, access.declaration);
        offsets.extend(offset_in(&access.name).map(|(_, offset, _)| offset));
    }
    for site in &block.sites {
        push(offsets, site.span);
        site.arguments.iter().for_each(|argument| push(offsets, *argument));
        site.annotations.iter().filter_map(|annotation| receiver(annotation)).for_each(|span| push(offsets, span));
    }
}

fn node_offsets(offsets: &mut Vec<usize>, node: &SyntaxNode) {
    push(offsets, node.span);
    node.children.iter().for_each(|child| node_offsets(offsets, child));
}

/// The span that a `ward:receiver:` annotation writes as text.
fn receiver(annotation: &str) -> Option<Span> {
    annotation.strip_prefix(member_lookup::RECEIVER).and_then(member_lookup::span)
}

/// `name` split around the offset it holds: the body name of a Rust closure (`closure@120(0)`) or a
/// synthetic variable of Kotlin (`$value@45`).
fn offset_in(name: &str) -> Option<(&str, usize, &str)> {
    let at = if name.starts_with('$') { name.find('@')? + 1 } else { name.rfind(CLOSURE)? + CLOSURE.len() };
    let (head, rest) = name.split_at(at);
    let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let (offset, tail) = rest.split_at(digits);
    Some((head, offset.parse().ok()?, tail))
}

/// `body` without the `line:column` after an angle-bracketed name, as in `<anonymous>@3:7`.
fn unplaced(body: &str) -> Cow<'_, str> {
    let mut kept = String::new();
    let mut rest = body;
    while let Some(at) = rest.find(">@") {
        let (head, tail) = rest.split_at(at + 1);
        kept.push_str(head);
        rest = after_place(tail).filter(|_| ends_with_bracketed_name(head)).unwrap_or_else(|| {
            kept.push('@');
            &tail[1..]
        });
    }
    if kept.is_empty() {
        return Cow::Borrowed(body);
    }
    kept.push_str(rest);
    Cow::Owned(kept)
}

/// Whether `head` ends with `<name>`.
fn ends_with_bracketed_name(head: &str) -> bool {
    head.strip_suffix('>')
        .and_then(|open| open.rsplit_once('<'))
        .is_some_and(|(_, name)| !name.is_empty() && name.chars().all(char::is_alphabetic))
}

/// What follows the `@line:column` that `tail` starts with.
fn after_place(tail: &str) -> Option<&str> {
    let digits = |text: &'_ str| text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let line = tail.strip_prefix('@')?;
    let column = line.get(digits(line)..).filter(|_| digits(line) > 0)?.strip_prefix(':')?;
    column.get(digits(column)..).filter(|_| digits(column) > 0)
}

/// The digest of one graph with its places as they are, for what is compared between runs: a comment above the graph moves
/// it. `salt` is what else the reader compares with the graph.
pub(super) fn exact(graph: &ControlFlowGraph, salt: impl Hash, digest_of: BytesDigest) -> String {
    let mut writer = Writer { ranks: None, bytes: Bytes::default() };
    salt.hash(&mut writer.bytes);
    writer.graph(graph);
    digest_of(&writer.bytes.0)
}

/// Writes one graph as bytes, its offsets ranked when it has `ranks`. Every part is destructured without `..`, so a new field fails to
/// compile until it is written; lists are written after their length.
struct Writer<'r> {
    ranks: Option<&'r Ranks>,
    bytes: Bytes,
}

impl Writer<'_> {
    fn graph(&mut self, graph: &ControlFlowGraph) {
        match self.ranks {
            Some(ranks) => {
                self.name(&unplaced(graph.body()));
                let (start, end) = extent(graph);
                (ranks.rank(start), ranks.rank(end)).hash(&mut self.bytes);
            }
            None => (graph.body(), graph.span()).hash(&mut self.bytes),
        }
        (graph.entry(), graph.exit(), graph.blocks().len()).hash(&mut self.bytes);
        graph.blocks().iter().for_each(|block| self.block(block));
    }

    fn block(&mut self, block: &BasicBlock) {
        let BasicBlock { id, nodes, successors, accesses, sites } = block;
        (id, successors).hash(&mut self.bytes);
        nodes.len().hash(&mut self.bytes);
        nodes.iter().for_each(|node| self.node(node));
        accesses.len().hash(&mut self.bytes);
        accesses.iter().for_each(|access| self.access(access));
        sites.len().hash(&mut self.bytes);
        sites.iter().for_each(|site| self.site(site));
    }

    fn node(&mut self, node: &SyntaxNode) {
        let SyntaxNode { kind, span, fields, children } = node;
        kind.as_str().hash(&mut self.bytes);
        self.span(*span);
        fields.len().hash(&mut self.bytes);
        fields.iter().for_each(|field| field.hash(&mut self.bytes));
        children.len().hash(&mut self.bytes);
        children.iter().for_each(|child| self.node(child));
    }

    fn access(&mut self, access: &VariableAccess) {
        let VariableAccess { name, kind, span, declaration } = access;
        self.name(name);
        kind.hash(&mut self.bytes);
        self.span(*span);
        self.span(*declaration);
    }

    fn site(&mut self, site: &FlowSite) {
        let FlowSite { kind, name, qualifier, receiver_type, annotations, arguments, span } = site;
        (kind, name, qualifier, receiver_type).hash(&mut self.bytes);
        annotations.len().hash(&mut self.bytes);
        annotations.iter().for_each(|annotation| self.annotation(annotation));
        arguments.len().hash(&mut self.bytes);
        arguments.iter().for_each(|argument| self.span(*argument));
        self.span(*span);
    }

    fn annotation(&mut self, annotation: &str) {
        let written = receiver(annotation).filter(|_| self.ranks.is_some());
        written.is_some().hash(&mut self.bytes);
        match written {
            Some(span) => self.span(span),
            None => annotation.hash(&mut self.bytes),
        }
    }

    /// A body or variable name, with an offset it holds as its rank.
    fn name(&mut self, name: &str) {
        let offset = self.ranks.and_then(|ranks| offset_in(name).map(|(head, offset, tail)| (head, ranks.rank(offset), tail)));
        offset.is_some().hash(&mut self.bytes);
        match offset {
            Some(ranked) => ranked.hash(&mut self.bytes),
            None => name.hash(&mut self.bytes),
        }
    }

    fn span(&mut self, span: Span) {
        match self.ranks {
            Some(ranks) => (span != Span::NOWHERE).then(|| (ranks.rank(span.start_offset()), ranks.rank(span.end_offset()))).hash(&mut self.bytes),
            None => span.hash(&mut self.bytes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AccessKind, FlowSiteKind};

    fn span(start: usize, end: usize) -> Span {
        Span::new(1, start + 1, 1, end + 1, start, end).expect("span")
    }

    /// A graph at `at` of one block that reads the variable `name` and calls `call` with
    /// `annotation`.
    fn graph(body: &str, at: usize, name: &str, call: &str, annotation: &str) -> ControlFlowGraph {
        let access = VariableAccess { name: name.into(), kind: AccessKind::Read, span: span(at + 1, at + 2), declaration: span(at, at + 1) };
        let site = FlowSite {
            kind: FlowSiteKind::Call,
            name: call.into(),
            qualifier: Default::default(),
            receiver_type: None,
            annotations: vec![annotation.to_owned()].into(),
            arguments: vec![span(at + 3, at + 4)].into(),
            span: span(at + 2, at + 5),
        };
        let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        blocks[0].accesses = vec![access];
        blocks[0].sites = vec![site];
        ControlFlowGraph::new(body, span(at, at + 9), blocks, 0, 1).expect("graph")
    }

    fn all(graphs: &[ControlFlowGraph]) -> String {
        GraphDigests::of(graphs, |bytes| format!("{bytes:?}")).all()
    }

    fn placed(line: usize, call: &str) -> ControlFlowGraph {
        graph(&format!("<anonymous>@{line}:3"), line * 10, "x", call, "")
    }

    #[test]
    fn a_move_of_every_graph_keeps_the_digest() {
        let at = |shift: usize, closure: usize| {
            vec![
                graph("Shop#price(1)", shift, &format!("$value@{shift}"), "run", &format!("ward:receiver:{shift},1,{shift},2,{},{}", shift + 1, shift + 2)),
                graph(&format!("Shop#closure@{closure}(0)"), closure, "x", "run", ""),
            ]
        };
        assert_eq!(all(&at(10, 30)), all(&at(17, 41)));
    }

    #[test]
    fn a_change_of_the_order_of_offsets_changes_the_digest() {
        let at = |first: usize, second: usize| vec![graph("a", first, "x", "run", ""), graph("b", second, "x", "run", "")];
        assert_ne!(all(&at(0, 20)), all(&at(20, 0)), "the second graph moved before the first");
        assert_ne!(all(&at(0, 20)), all(&at(0, 5)), "the second graph moved into the first");
        let receiver = |offset: usize| vec![graph("a", 10, "x", "run", &format!("ward:receiver:1,1,1,2,{offset},16"))];
        assert_ne!(all(&receiver(11)), all(&receiver(13)), "the receiver is another node");
    }

    /// Two anonymous functions have one name without their places: their order tells them apart.
    #[test]
    fn two_anonymous_functions_that_swap_places_change_the_digest_of_the_file() {
        let base = [placed(1, "run"), placed(2, "stop")];
        assert_eq!(all(&base), all(&[placed(4, "run"), placed(9, "stop")]));
        assert_ne!(all(&base), all(&[placed(1, "stop"), placed(2, "run")]));
    }

    /// A module graph may start above its first statement, after a comment, and a declaration that
    /// is in no file stays at the start of the text: neither tells a reader anything.
    #[test]
    fn only_what_a_graph_holds_places_it() {
        let module = |start: usize, first: usize| {
            let graph = graph("<module>", first, "x", "run", "");
            let mut blocks = graph.blocks().to_vec();
            blocks[0].accesses[0].declaration = Span::NOWHERE;
            vec![ControlFlowGraph::new("<module>", span(start, first + 9), blocks, 0, 1).expect("graph")]
        };
        assert_eq!(all(&module(0, 0)), all(&module(3, 4)), "a comment above the first statement");
        let mark = |start: usize| {
            let blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
            ControlFlowGraph::new("a", span(start, start + 1), blocks, 0, 1).expect("graph")
        };
        assert_ne!(all(&[mark(0), mark(5)]), all(&[mark(5), mark(0)]), "a graph that holds nothing keeps its place");
    }

    #[test]
    fn only_the_place_after_a_bracketed_name_is_left_out() {
        assert_eq!(unplaced("<anonymous>@12:7"), "<anonymous>");
        assert_eq!(unplaced("a.b#<lambda>@1:2"), "a.b#<lambda>");
        for kept in ["user@12:7", "<a b>@1:2", "<anonymous>@x:1", "<anonymous>@1", "x>@1:2"] {
            assert_eq!(unplaced(kept), kept);
        }
        let called = |name: &str| all(&[graph("a", 0, "x", name, "")]);
        assert_ne!(called("<a>@1:2"), called("<a>@3:4"), "a site name is written as it is");
    }
}
