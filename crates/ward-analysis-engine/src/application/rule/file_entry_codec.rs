//! The text a stored file entry is kept as: the digest of its body on a line of its own, then the
//! body. The body is a table of the distinct strings, each with its length, and then the entry,
//! which names strings by their place in the table. A number is written as ASCII bytes of six bits
//! each, with 0x40 set on every byte but the last, so the whole text is valid UTF-8. A span is
//! written as the difference from the span written before it. Anything that does not decode exactly
//! is no entry.

mod wire;

use super::cache::{decode_summary, encode_summary};
use super::file_entry::FileEntry;
use std::collections::{BTreeSet, HashMap};
use wire::{number_to, Cursor, Decoded, NotAnEntry};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, FileSummary, FlowEdge, FlowEdgeKind, FlowName, FlowNames, FlowSite, FlowSiteKind, KindNames, Reference, Span, Symbol,
    SyntaxNode, VariableAccess,
};

/// The kinds of an enum in the order of their codes, written once: the table the reader indexes, and the match the writer numbers a kind with, which does not compile while a variant is missing.
macro_rules! numbered_kinds {
    ($kind:ident, $table:ident, $code:ident: $($variant:ident),+) => {
        const $table: &[$kind] = &[$($kind::$variant),+];

        fn $code(kind: $kind) -> usize {
            enum Code {
                $($variant),+
            }
            match kind {
                $($kind::$variant => Code::$variant as usize),+
            }
        }
    };
}

numbered_kinds!(AccessKind, ACCESS_KINDS, access_code: Declare, Write, Parameter, Read, Capture);
numbered_kinds!(FlowSiteKind, SITE_KINDS, site_code: Call, MemberRead, MemberWrite, Parameter, StringBuild, Literal, QueryPart, ContentType, Validated);
numbered_kinds!(FlowEdgeKind, EDGE_KINDS, edge_code: Normal, True, False, Exception);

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
    read_entry(body).ok()
}

fn read_entry(body: &[u8]) -> Decoded<FileEntry> {
    let mut reader = Reader { cursor: Cursor::new(body), strings: Vec::new(), names: KindNames::default(), flow_names: FlowNames::default(), offset: 0, line: 0 };
    reader.strings = reader.list(|reader| reader.cursor.text())?;
    let summary = reader.option(Reader::summary)?;
    let graphs = reader.option(|reader| reader.list(Reader::graph))?;
    let tree_digest = reader.option(Reader::string)?;
    let subtype_names = reader.set()?;
    reader.cursor.at_end().then_some(FileEntry { summary, graphs, tree_digest, subtype_names }).ok_or(NotAnEntry)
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
        self.number(edge_code(*kind));
    }

    fn access(&mut self, access: &'a VariableAccess) {
        let VariableAccess { name, kind, span, declaration } = access;
        self.string(name);
        self.number(access_code(*kind));
        self.span(*span);
        self.span(*declaration);
    }

    fn site(&mut self, site: &'a FlowSite) {
        let FlowSite { kind, name, qualifier, receiver_type, annotations, arguments, span } = site;
        self.number(site_code(*kind));
        self.string(name);
        self.string(qualifier);
        self.option(receiver_type.as_ref(), |writer, receiver| writer.string(receiver));
        self.list(annotations, |writer, annotation| writer.string(annotation));
        self.list(arguments, |writer, argument| writer.span(*argument));
        self.span(*span);
    }
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    strings: Vec<&'a str>,
    names: KindNames,
    /// The names of the graphs of this file, so that equal ones share one text.
    flow_names: FlowNames,
    offset: usize,
    line: usize,
}

// The strings, lists and spans of an entry.
impl<'a> Reader<'a> {
    fn name(&mut self) -> Decoded<&'a str> {
        let place = self.cursor.number()?;
        self.strings.get(place).copied().ok_or(NotAnEntry)
    }

    fn string(&mut self) -> Decoded<String> {
        self.name().map(str::to_owned)
    }

    fn flow_name(&mut self) -> Decoded<FlowName> {
        let text = self.name()?;
        Ok(self.flow_names.name(text))
    }

    /// A count and as many items. Every item takes at least a byte, so a count beyond the text ends
    /// at its end, and nothing is allocated for it.
    fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> Decoded<T>) -> Decoded<Vec<T>> {
        let count = self.cursor.number()?;
        let mut items: Vec<T> = (0..count).map(|_| read(self)).collect::<Decoded<_>>()?;
        // a list collected from results grows by doubling, and the graphs of every file keep it (#1395)
        items.shrink_to_fit();
        Ok(items)
    }

    fn option<T>(&mut self, read: impl FnOnce(&mut Self) -> Decoded<T>) -> Decoded<Option<T>> {
        if self.cursor.flag()? { read(self).map(Some) } else { Ok(None) }
    }

    fn set(&mut self) -> Decoded<BTreeSet<String>> {
        let count = self.cursor.number()?;
        (0..count).map(|_| self.string()).collect()
    }

    fn span(&mut self) -> Decoded<Span> {
        let start = self.cursor.moved(self.offset)?;
        let end = start.checked_add(self.cursor.number()?).ok_or(NotAnEntry)?;
        let start_line = self.cursor.moved(self.line)?;
        let end_line = start_line.checked_add(self.cursor.number()?).ok_or(NotAnEntry)?;
        let (start_column, end_column) = (self.cursor.number()?, self.cursor.number()?);
        (self.offset, self.line) = (start, start_line);
        Span::new(start_line, start_column, end_line, end_column, start, end).map_err(|_| NotAnEntry)
    }
}

// The summary and the graphs.
impl Reader<'_> {
    fn summary(&mut self) -> Decoded<FileSummary> {
        Ok(FileSummary {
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

    fn symbol(&mut self) -> Decoded<Symbol> {
        Ok(Symbol { name: self.string()?, span: self.span()?, kind: self.string()?, detail: self.string()? })
    }

    fn reference(&mut self) -> Decoded<Reference> {
        Ok(Reference { specifier: self.string()?, span: self.span()?, deferred: self.cursor.flag()? })
    }

    fn graph(&mut self) -> Decoded<ControlFlowGraph> {
        let body = self.name()?;
        let span = self.span()?;
        let (entry, exit) = (self.cursor.number()?, self.cursor.number()?);
        let blocks = self.list(Self::block)?;
        ControlFlowGraph::new(body, span, blocks, entry, exit).map_err(|_| NotAnEntry)
    }

    fn block(&mut self) -> Decoded<BasicBlock> {
        Ok(BasicBlock {
            id: self.cursor.number()?,
            nodes: self.list(Self::node)?.into(),
            successors: self.list(Self::edge)?,
            accesses: self.list(Self::access)?,
            sites: self.list(Self::site)?,
        })
    }

    /// The tree written by `Writer::node`, built with its own stack.
    fn node(&mut self) -> Decoded<SyntaxNode> {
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
                let Some((parent, missing, children)) = open.last_mut() else { return Ok(done) };
                children.push(done);
                *missing -= 1;
                if *missing > 0 {
                    break;
                }
                parent.children = std::mem::take(children).into();
                done = open.pop().ok_or(NotAnEntry)?.0;
            }
        }
    }

    /// A node without its children, and how many it has.
    fn one_node(&mut self) -> Decoded<(SyntaxNode, usize)> {
        let kind = self.name()?;
        let kind = self.names.kind(kind);
        let mut node = SyntaxNode::leaf(kind, self.span()?);
        for _ in 0..self.cursor.number()? {
            let name = self.name()?;
            let name = self.names.kind(name);
            node.fields.insert(name, self.string()?);
        }
        let children = self.cursor.number()?;
        Ok((node, children))
    }

    fn edge(&mut self) -> Decoded<FlowEdge> {
        Ok(FlowEdge { target: self.cursor.number()?, kind: self.cursor.one_of(EDGE_KINDS)? })
    }

    fn access(&mut self) -> Decoded<VariableAccess> {
        Ok(VariableAccess { name: self.flow_name()?, kind: self.cursor.one_of(ACCESS_KINDS)?, span: self.span()?, declaration: self.span()? })
    }

    fn site(&mut self) -> Decoded<FlowSite> {
        Ok(FlowSite {
            kind: self.cursor.one_of(SITE_KINDS)?,
            name: self.flow_name()?,
            qualifier: self.flow_name()?,
            receiver_type: self.option(Self::flow_name)?,
            annotations: self.list(Self::flow_name)?.into(),
            arguments: self.list(Self::span)?.into(),
            span: self.span()?,
        })
    }
}

#[cfg(test)]
mod tests;
