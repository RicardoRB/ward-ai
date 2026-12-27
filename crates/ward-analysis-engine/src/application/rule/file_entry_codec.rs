//! The text a stored file entry is kept as: the digest of its body on a line of its own, then the
//! body. The body is a table of the distinct strings, each with its length, and then the entry,
//! which names strings by their place in the table. A number is written as ASCII bytes of six bits
//! each, with 0x40 set on every byte but the last, so the whole text is valid UTF-8. A span is
//! written as the difference from the span written before it. Anything that does not decode exactly
//! is no entry.

use super::cache::{decode_summary, encode_summary};
use super::file_entry::FileEntry;
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, FileSummary, FlowEdge, FlowEdgeKind, FlowSite, FlowSiteKind, KindNames, Reference, Span, Symbol,
    SyntaxNode, VariableAccess,
};

const ACCESS_KINDS: [AccessKind; 5] = [AccessKind::Declare, AccessKind::Write, AccessKind::Parameter, AccessKind::Read, AccessKind::Capture];
const SITE_KINDS: [FlowSiteKind; 9] = [
    FlowSiteKind::Call,
    FlowSiteKind::MemberRead,
    FlowSiteKind::MemberWrite,
    FlowSiteKind::Parameter,
    FlowSiteKind::StringBuild,
    FlowSiteKind::Literal,
    FlowSiteKind::QueryPart,
    FlowSiteKind::ContentType,
    FlowSiteKind::Validated,
];
const EDGE_KINDS: [FlowEdgeKind; 4] = [FlowEdgeKind::Normal, FlowEdgeKind::True, FlowEdgeKind::False, FlowEdgeKind::Exception];

const DATA_BITS: u32 = 6;
const DATA: u64 = 0x3f;
const MORE: u8 = 0x40;

/// The text of `entry`.
pub(super) fn encode(entry: &FileEntry) -> String {
    let FileEntry { summary, graphs, tree_digest, subtype_names } = entry;
    let mut writer = Writer::default();
    writer.option(summary.as_ref(), Writer::summary);
    writer.option(graphs.as_ref(), |writer, graphs| writer.list(graphs, Writer::graph));
    writer.option(tree_digest.as_ref(), |writer, digest| writer.string(digest));
    writer.set(subtype_names);
    encode_summary(&writer.body())
}

/// The entry in `text`; none when `text` is not exactly one.
pub(super) fn decode(text: &str) -> Option<FileEntry> {
    decode_body(decode_summary(text)?.as_bytes())
}

/// [`decode`] of the text after its digest line.
fn decode_body(body: &[u8]) -> Option<FileEntry> {
    let mut reader = Reader { body, at: 0, strings: Vec::new(), names: KindNames::default(), offset: 0, line: 0 };
    reader.strings = reader.list(Reader::text)?;
    let summary = reader.option(Reader::summary)?;
    let graphs = reader.option(|reader| reader.list(Reader::graph))?;
    let tree_digest = reader.option(Reader::string)?;
    let subtype_names = reader.set()?;
    (reader.at == body.len()).then_some(FileEntry { summary, graphs, tree_digest, subtype_names })
}

fn number_to(out: &mut String, mut value: u64) {
    while value > DATA {
        out.push(char::from((value & DATA) as u8 | MORE));
        value >>= DATA_BITS;
    }
    out.push(char::from(value as u8));
}

#[derive(Default)]
struct Writer<'a> {
    table: HashMap<&'a str, usize>,
    strings: Vec<&'a str>,
    data: String,
    offset: usize,
    line: usize,
}

// The numbers, strings and lists of an entry.
impl<'a> Writer<'a> {
    /// The string table followed by what was written.
    fn body(self) -> String {
        let mut body = String::new();
        number_to(&mut body, self.strings.len() as u64);
        for text in &self.strings {
            number_to(&mut body, text.len() as u64);
            body.push_str(text);
        }
        body.push_str(&self.data);
        body
    }

    fn number(&mut self, value: usize) {
        number_to(&mut self.data, value as u64);
    }

    /// The difference of `value` from `before`, with its sign in the lowest bit.
    fn difference(&mut self, value: usize, before: usize) {
        let difference = value as i64 - before as i64;
        number_to(&mut self.data, ((difference << 1) ^ (difference >> 63)) as u64);
    }

    fn string(&mut self, text: &'a str) {
        let next = self.strings.len();
        let place = *self.table.entry(text).or_insert(next);
        if place == next {
            self.strings.push(text);
        }
        self.number(place);
    }

    fn list<T>(&mut self, items: &'a [T], mut write: impl FnMut(&mut Self, &'a T)) {
        self.number(items.len());
        items.iter().for_each(|item| write(self, item));
    }

    fn option<T>(&mut self, value: Option<&'a T>, write: impl FnOnce(&mut Self, &'a T)) {
        self.number(usize::from(value.is_some()));
        if let Some(value) = value {
            write(self, value);
        }
    }

    fn set(&mut self, names: &'a BTreeSet<String>) {
        self.number(names.len());
        names.iter().for_each(|name| self.string(name));
    }

    fn span(&mut self, span: Span) {
        self.difference(span.start_offset(), self.offset);
        self.number(span.end_offset() - span.start_offset());
        self.difference(span.start_line(), self.line);
        self.number(span.end_line() - span.start_line());
        self.number(span.start_column());
        self.number(span.end_column());
        self.offset = span.start_offset();
        self.line = span.start_line();
    }
}

// The summary and the graphs.
impl<'a> Writer<'a> {
    fn summary(&mut self, summary: &'a FileSummary) {
        let FileSummary { path, exports, imports, declared, used_names, assigned_names, declared_types, base_types, global_imports, types_digest } = summary;
        self.string(path);
        self.list(exports, Self::symbol);
        self.list(imports, Self::reference);
        self.list(declared, Self::symbol);
        for names in [used_names, assigned_names, declared_types, base_types, global_imports] {
            self.set(names);
        }
        self.string(types_digest);
    }

    fn symbol(&mut self, symbol: &'a Symbol) {
        let Symbol { name, span, kind, detail } = symbol;
        self.string(name);
        self.span(*span);
        self.string(kind);
        self.string(detail);
    }

    fn reference(&mut self, reference: &'a Reference) {
        let Reference { specifier, span, deferred } = reference;
        self.string(specifier);
        self.span(*span);
        self.number(usize::from(*deferred));
    }

    fn graph(&mut self, graph: &'a ControlFlowGraph) {
        self.string(graph.body());
        self.span(graph.span());
        self.number(graph.entry());
        self.number(graph.exit());
        self.list(graph.blocks(), Self::block);
    }

    fn block(&mut self, block: &'a BasicBlock) {
        let BasicBlock { id, nodes, successors, accesses, sites } = block;
        self.number(*id);
        self.list(nodes, Self::node);
        self.list(successors, Self::edge);
        self.list(accesses, Self::access);
        self.list(sites, Self::site);
    }

    /// The tree of `node` in preorder, each node with the number of its children. It walks with its
    /// own stack, so a tree of any depth is written.
    fn node(&mut self, node: &'a SyntaxNode) {
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            let SyntaxNode { kind, span, fields, children } = node;
            self.string(kind.as_str());
            self.span(*span);
            self.number(fields.len());
            for (name, value) in fields.iter() {
                self.string(name);
                self.string(value);
            }
            self.number(children.len());
            pending.extend(children.iter().rev());
        }
    }

    fn edge(&mut self, edge: &'a FlowEdge) {
        let FlowEdge { target, kind } = edge;
        self.number(*target);
        self.number(match kind {
            FlowEdgeKind::Normal => 0,
            FlowEdgeKind::True => 1,
            FlowEdgeKind::False => 2,
            FlowEdgeKind::Exception => 3,
        });
    }

    fn access(&mut self, access: &'a VariableAccess) {
        let VariableAccess { name, kind, span, declaration } = access;
        self.string(name);
        self.number(match kind {
            AccessKind::Declare => 0,
            AccessKind::Write => 1,
            AccessKind::Parameter => 2,
            AccessKind::Read => 3,
            AccessKind::Capture => 4,
        });
        self.span(*span);
        self.span(*declaration);
    }

    fn site(&mut self, site: &'a FlowSite) {
        let FlowSite { kind, name, qualifier, receiver_type, annotations, arguments, span } = site;
        self.number(match kind {
            FlowSiteKind::Call => 0,
            FlowSiteKind::MemberRead => 1,
            FlowSiteKind::MemberWrite => 2,
            FlowSiteKind::Parameter => 3,
            FlowSiteKind::StringBuild => 4,
            FlowSiteKind::Literal => 5,
            FlowSiteKind::QueryPart => 6,
            FlowSiteKind::ContentType => 7,
            FlowSiteKind::Validated => 8,
        });
        self.string(name);
        self.string(qualifier);
        self.option(receiver_type.as_ref(), |writer, receiver| writer.string(receiver));
        self.list(annotations, |writer, annotation| writer.string(annotation));
        self.list(arguments, |writer, argument| writer.span(*argument));
        self.span(*span);
    }
}

struct Reader<'a> {
    body: &'a [u8],
    at: usize,
    strings: Vec<&'a str>,
    names: KindNames,
    offset: usize,
    line: usize,
}

// The numbers, strings and lists of an entry.
impl<'a> Reader<'a> {
    fn wide(&mut self) -> Option<u64> {
        let (mut value, mut shift) = (0_u64, 0_u32);
        loop {
            let byte = *self.body.get(self.at)?;
            self.at += 1;
            let bits = u64::from(byte) & DATA;
            if byte >= 0x80 || shift >= u64::BITS || (bits << shift) >> shift != bits {
                return None;
            }
            value |= bits << shift;
            if byte & MORE == 0 {
                return Some(value);
            }
            shift += DATA_BITS;
        }
    }

    fn number(&mut self) -> Option<usize> {
        usize::try_from(self.wide()?).ok()
    }

    /// `before` moved by the next difference.
    fn moved(&mut self, before: usize) -> Option<usize> {
        let coded = self.wide()?;
        let difference = (coded >> 1) as i64 ^ -((coded & 1) as i64);
        usize::try_from(i64::try_from(before).ok()?.checked_add(difference)?).ok()
    }

    /// An entry of the string table.
    fn text(&mut self) -> Option<&'a str> {
        let length = self.number()?;
        let end = self.at.checked_add(length)?;
        let text = std::str::from_utf8(self.body.get(self.at..end)?).ok()?;
        self.at = end;
        Some(text)
    }

    fn name(&mut self) -> Option<&'a str> {
        let place = self.number()?;
        self.strings.get(place).copied()
    }

    fn string(&mut self) -> Option<String> {
        self.name().map(str::to_owned)
    }

    fn flag(&mut self) -> Option<bool> {
        match self.number()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn one_of<T: Copy>(&mut self, kinds: &[T]) -> Option<T> {
        let place = self.number()?;
        kinds.get(place).copied()
    }

    /// A count and as many items. Every item takes at least a byte, so a count beyond the text ends
    /// at its end, and nothing is allocated for it.
    fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let count = self.number()?;
        (0..count).map(|_| read(self)).collect()
    }

    fn option<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<Option<T>> {
        if self.flag()? { read(self).map(Some) } else { Some(None) }
    }

    fn set(&mut self) -> Option<BTreeSet<String>> {
        let count = self.number()?;
        (0..count).map(|_| self.string()).collect()
    }

    fn span(&mut self) -> Option<Span> {
        let start = self.moved(self.offset)?;
        let end = start.checked_add(self.number()?)?;
        let start_line = self.moved(self.line)?;
        let end_line = start_line.checked_add(self.number()?)?;
        let (start_column, end_column) = (self.number()?, self.number()?);
        (self.offset, self.line) = (start, start_line);
        Span::new(start_line, start_column, end_line, end_column, start, end).ok()
    }
}

// The summary and the graphs.
impl Reader<'_> {
    fn summary(&mut self) -> Option<FileSummary> {
        Some(FileSummary {
            path: self.string()?,
            exports: self.list(Self::symbol)?,
            imports: self.list(Self::reference)?,
            declared: self.list(Self::symbol)?,
            used_names: self.set()?,
            assigned_names: self.set()?,
            declared_types: self.set()?,
            base_types: self.set()?,
            global_imports: self.set()?,
            types_digest: self.string()?,
        })
    }

    fn symbol(&mut self) -> Option<Symbol> {
        Some(Symbol { name: self.string()?, span: self.span()?, kind: self.string()?, detail: self.string()? })
    }

    fn reference(&mut self) -> Option<Reference> {
        Some(Reference { specifier: self.string()?, span: self.span()?, deferred: self.flag()? })
    }

    fn graph(&mut self) -> Option<ControlFlowGraph> {
        let body = self.name()?;
        let span = self.span()?;
        let (entry, exit) = (self.number()?, self.number()?);
        let blocks = self.list(Self::block)?;
        ControlFlowGraph::new(body, span, blocks, entry, exit).ok()
    }

    fn block(&mut self) -> Option<BasicBlock> {
        Some(BasicBlock {
            id: self.number()?,
            nodes: self.list(Self::node)?.into(),
            successors: self.list(Self::edge)?,
            accesses: self.list(Self::access)?,
            sites: self.list(Self::site)?,
        })
    }

    /// The tree written by `Writer::node`, built with its own stack.
    fn node(&mut self) -> Option<SyntaxNode> {
        // Each open node with the children it still misses.
        let mut open: Vec<(SyntaxNode, usize, Vec<SyntaxNode>)> = Vec::new();
        loop {
            let (node, missing) = self.one_node()?;
            if missing > 0 {
                open.push((node, missing, Vec::new()));
                continue;
            }
            let mut done = node;
            loop {
                let Some((parent, missing, children)) = open.last_mut() else { return Some(done) };
                children.push(done);
                *missing -= 1;
                if *missing > 0 {
                    break;
                }
                parent.children = std::mem::take(children).into();
                done = open.pop()?.0;
            }
        }
    }

    /// A node without its children, and how many it has.
    fn one_node(&mut self) -> Option<(SyntaxNode, usize)> {
        let kind = self.name()?;
        let kind = self.names.kind(kind);
        let mut node = SyntaxNode::leaf(kind, self.span()?);
        for _ in 0..self.number()? {
            let name = self.name()?;
            let name = self.names.kind(name);
            node.fields.insert(name, self.string()?);
        }
        let children = self.number()?;
        Some((node, children))
    }

    fn edge(&mut self) -> Option<FlowEdge> {
        Some(FlowEdge { target: self.number()?, kind: self.one_of(&EDGE_KINDS)? })
    }

    fn access(&mut self) -> Option<VariableAccess> {
        Some(VariableAccess { name: self.string()?, kind: self.one_of(&ACCESS_KINDS)?, span: self.span()?, declaration: self.span()? })
    }

    fn site(&mut self) -> Option<FlowSite> {
        Some(FlowSite {
            kind: self.one_of(&SITE_KINDS)?,
            name: self.string()?,
            qualifier: self.string()?,
            receiver_type: self.option(Self::string)?,
            annotations: self.list(Self::string)?,
            arguments: self.list(Self::span)?,
            span: self.span()?,
        })
    }
}

#[cfg(test)]
mod tests;
