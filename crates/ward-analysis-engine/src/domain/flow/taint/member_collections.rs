//! Proves that a method gives a non-null value only for a key of a collection that holds keys of
//! the program only, as 0.12.x's `MemberCollections`, `MemberReturns` and `CollectionLocals` do.
//!
//! The method returns `null` on every path except inside `if (C.has(p))`, where `p` is its one
//! parameter and `C` a local assigned once from `await getter()` and used only to call `has`,
//! `get`, `keys`, `values`, `entries` and `set` on. The getter returns the one collection `V` that
//! its file writes to; every call of the getter in the project assigns its result to a local used
//! the same way, so no code holds `V` but through those calls; and the key of every `set` call
//! through `V` or one of those locals carries no taint of the specification. The frontend marks the
//! returns of the bodies with `<returned>`.
//!
//! shortcut: the callers of the getter are the calls named like it in the graphs given, and a
//! getter passed as a value or imported under another name is not followed; upgrade when a project
//! hands its collections out through function values.

use super::entry::TaintEntry;
use super::file;
use super::guarded_calls;
use super::local::LocalMethod;
use super::member_lookups::{assignments, RETURNED};
use super::returns;
use super::spans;
use super::spec::TaintSpec;
use crate::domain::regex::JavaRegex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{AccessKind, BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, SyntaxNode, VariableAccess, FlowName, FlowNames};

const SET: &str = "set";
const TEXT: &str = "text";
const USES: [&str; 6] = ["has", "get", "keys", "values", "entries", "set"];

static INITIALIZER: LazyLock<Option<JavaRegex>> = LazyLock::new(|| {
    JavaRegex::new(r"^(?:const|let|var)([A-Za-z_$][\w$]*)(?::[^=]+)?=(?:await)?(?:[\w$]+\.)*([\w$]+)\(\);?$").ok()
});

/// The keywords that start a statement `INITIALIZER` matches.
const DECLARATIONS: [&str; 3] = ["const", "let", "var"];

/// The graphs as the graphs of another file are read.
///
/// `graphs` with only what such a reader reads of their syntax nodes (#1395): the span of each node, the mark and the value of a return statement (see `returns`), the
/// text of the statements that `initialized` matches, and in the statements that read a local of one
/// of those, the read and the tokens that `following` reads after it. A new reader of a node adds what it
/// reads here; verify mode compares the findings of both forms.
///
/// The graphs of one call share one text for equal names, so a caller gives the graphs of one file.
#[must_use]
pub fn slim(graphs: &[ControlFlowGraph]) -> Vec<ControlFlowGraph> {
    let mut names = FlowNames::default();
    graphs.iter().map(|graph| slim_graph(graph, &mut names)).collect()
}

fn slim_graph(graph: &ControlFlowGraph, names: &mut FlowNames) -> ControlFlowGraph {
    let reads = local_reads(graph);
    let blocks = graph
        .blocks()
        .iter()
        .map(|block| {
            let nodes: Vec<SyntaxNode> = block.nodes.iter().map(|node| slim_node(node, &reads)).collect();
            let mut slim = BasicBlock { nodes: nodes.into(), ..block.clone() };
            slim.accesses.iter_mut().for_each(|access| access.name = names.shared(&access.name));
            slim.sites.iter_mut().for_each(|site| share_names(site, names));
            slim
        })
        .collect();
    ControlFlowGraph::new(graph.body(), graph.span(), blocks, graph.entry(), graph.exit()).unwrap_or_else(|_| graph.clone())
}

/// Makes the texts of `site` the ones that `names` holds.
fn share_names(site: &mut FlowSite, names: &mut FlowNames) {
    site.name = names.shared(&site.name);
    site.qualifier = names.shared(&site.qualifier);
    site.receiver_type = site.receiver_type.as_ref().map(|receiver| names.shared(receiver));
    site.annotations.iter_mut().for_each(|annotation| *annotation = names.shared(annotation));
}

/// The start and end offsets of each read of a local that a statement of `graph` initializes with
/// a call.
fn local_reads(graph: &ControlFlowGraph) -> BTreeSet<(usize, usize)> {
    let locals: BTreeSet<String> = graph.blocks().iter().flat_map(|block| block.nodes.iter()).filter_map(initialized_local).collect();
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.accesses.iter())
        .filter(|access| access.kind == AccessKind::Read && locals.contains(access.name.as_str()))
        .map(|access| (access.span.start_offset(), access.span.end_offset()))
        .collect()
}

/// The local of the statement `node` when `INITIALIZER` matches it.
fn initialized_local(node: &SyntaxNode) -> Option<String> {
    let first = first_token(node);
    if !DECLARATIONS.iter().any(|keyword| first.starts_with(keyword)) {
        return None;
    }
    INITIALIZER.as_ref()?.whole_captures(&text(node))?.get(1).map(str::to_owned)
}

fn first_token(node: &SyntaxNode) -> &str {
    node.children.iter().next().map_or_else(|| node.fields.get(TEXT).map_or("", String::as_str), first_token)
}

fn slim_node(node: &SyntaxNode, reads: &BTreeSet<(usize, usize)>) -> SyntaxNode {
    if initialized_local(node).is_some() {
        return slim_initializer(node, reads);
    }
    let tokens = read_tokens(node, reads);
    if returns::is_return_statement(node) {
        returns::slim(node, tokens)
    } else {
        SyntaxNode { children: tokens.into(), ..SyntaxNode::leaf("", node.span) }
    }
}

/// The statement `node` that `INITIALIZER` matches, with what is read of it: its text, and where it
/// reads such a local, its tokens. Without a read it is one leaf that holds the whole text, not the
/// subtree of the statement.
fn slim_initializer(node: &SyntaxNode, reads: &BTreeSet<(usize, usize)>) -> SyntaxNode {
    let mut slim = SyntaxNode::leaf("", node.span);
    if holds_a_read(node, reads) {
        let mut leaves = Vec::new();
        collect(node, &mut leaves);
        slim.children = leaves.into_iter().map(token_of).collect();
    } else {
        slim.fields.insert(TEXT, text(node));
    }
    slim
}

/// The token `leaf` with its text only.
fn token_of(leaf: &SyntaxNode) -> SyntaxNode {
    let mut token = SyntaxNode::leaf("", leaf.span);
    if let Some(value) = leaf.fields.get(TEXT) {
        token.fields.insert(TEXT, value.clone());
    }
    token
}

/// Whether one of `reads` lies in `node`.
fn holds_a_read(node: &SyntaxNode, reads: &BTreeSet<(usize, usize)>) -> bool {
    let (start, end) = (node.span.start_offset(), node.span.end_offset());
    reads.range((start, start)..=(end, end)).next().is_some()
}

/// The leaves of `node` that `following` reads: each of `reads` and the tokens after it.
fn read_tokens(node: &SyntaxNode, reads: &BTreeSet<(usize, usize)>) -> Vec<SyntaxNode> {
    if !holds_a_read(node, reads) {
        return Vec::new();
    }
    let mut leaves = Vec::new();
    collect(node, &mut leaves);
    let mut left = 0_usize;
    leaves
        .into_iter()
        .filter(|leaf| {
            if reads.contains(&(leaf.span.start_offset(), leaf.span.end_offset())) {
                left = FOLLOWING_TOKENS + 1;
            }
            let kept = left > 0;
            left = left.saturating_sub(1);
            kept
        })
        .map(token_of)
        .collect()
}

/// Whether `method` gives a value only for a key of a collection of keys of the program.
pub(super) fn holds(
    method: &LocalMethod,
    methods: &BTreeMap<String, LocalMethod>,
    universe: &[ControlFlowGraph],
    spec: &TaintSpec,
) -> bool {
    let Some((_, member)) = member(method).filter(|_| method.arity == 1) else {
        return false;
    };
    let Some(getter) = getter(method, &member, methods) else {
        return false;
    };
    let Some(collection) = returned(&getter.graph) else {
        return false;
    };
    let Some(mut written) = callers_hold(getter, universe) else {
        return false;
    };
    written.insert(collection);
    written.insert(member);
    keys_of_program(&written, universe, spec)
}

/// The one method that the call initializing `local` reaches, when there is exactly one.
fn getter<'a>(method: &LocalMethod, local: &str, methods: &'a BTreeMap<String, LocalMethod>) -> Option<&'a LocalMethod> {
    let graph = &method.graph;
    let calls: Vec<&FlowSite> = sites(graph)
        .filter(|site| site.kind == FlowSiteKind::Call && site.arguments.is_empty())
        .filter(|site| initialized(graph, site).as_deref() == Some(local))
        .collect();
    let [call] = calls.as_slice() else {
        return None;
    };
    let reached: Vec<&LocalMethod> = methods.values().filter(|other| guarded_calls::calls(other, call)).collect();
    match reached.as_slice() {
        [one] => Some(one),
        _ => None,
    }
}

/// The locals that every call of the getter in the graphs assigns its result to, when each call
/// does only that; `None` when a call hands the collection on.
fn callers_hold(getter: &LocalMethod, universe: &[ControlFlowGraph]) -> Option<BTreeSet<String>> {
    let mut aliases = BTreeSet::new();
    for graph in universe {
        for site in sites(graph).filter(|site| site.kind == FlowSiteKind::Call && site.name == getter.name) {
            aliases.insert(initialized(graph, site)?);
        }
    }
    Some(aliases)
}

/// Whether no key written through one of the names carries taint in the graphs of the project: the
/// collection itself and the locals that hold it.
fn keys_of_program(names: &BTreeSet<String>, universe: &[ControlFlowGraph], spec: &TaintSpec) -> bool {
    let writes = names
        .iter()
        .map(|name| TaintEntry::new(FlowSiteKind::Call, SET, None, Some(name.clone()), vec![0]))
        .collect();
    let checked = TaintSpec::new(spec.sources.clone(), writes, spec.sanitizers.clone(), spec.propagators.clone());
    file::run_without_members(universe, &checked).is_empty()
}

/// The parameter and the collection that every non-null return of the body depends on.
pub(super) fn member(method: &LocalMethod) -> Option<(String, String)> {
    let graph = &method.graph;
    let marks = marks(graph);
    let members: Vec<&FlowSite> = marks.iter().copied().filter(|mark| kind(mark) == "member").collect();
    let parameters = method.parameters();
    let pairs: BTreeSet<(&str, &str)> = members.iter().map(|mark| (mark.qualifier.as_str(), annotation(mark, 1))).collect();
    let only = covered(graph, &marks) && marks.iter().all(|mark| matches!(kind(mark), "member" | "null"));
    let first = members.first()?;
    (parameters.len() == method.arity
        && only
        && pairs.len() == 1
        && parameters.iter().any(|parameter| *parameter == first.qualifier)
        && assignments(graph, &first.qualifier) == 1)
        .then(|| (first.qualifier.to_string(), annotation(first, 1).to_owned()))
}

/// The collection that every return of the getter gives back, when they all give the same one.
fn returned(graph: &ControlFlowGraph) -> Option<String> {
    let marks = marks(graph);
    let names: BTreeSet<&str> = marks
        .iter()
        .map(|mark| if kind(mark) == "collection" { mark.qualifier.as_str() } else { "" })
        .collect();
    let name = names.iter().next().copied()?;
    (names.len() == 1 && !name.is_empty() && covered(graph, &marks)).then(|| name.to_owned())
}

fn sites(graph: &ControlFlowGraph) -> impl Iterator<Item = &FlowSite> {
    graph.blocks().iter().flat_map(|block| block.sites.iter())
}

fn marks(graph: &ControlFlowGraph) -> Vec<&FlowSite> {
    sites(graph).filter(|site| site.name == RETURNED).collect()
}

fn annotation(mark: &FlowSite, index: usize) -> &str {
    mark.annotations.get(index).map_or("", FlowName::as_str)
}

fn kind(mark: &FlowSite) -> &str {
    annotation(mark, 0)
}

/// Whether every return statement of the body carries a mark, and there is at least one.
fn covered(graph: &ControlFlowGraph, marks: &[&FlowSite]) -> bool {
    let returns: Vec<&SyntaxNode> = graph
        .blocks()
        .iter()
        .flat_map(|block| block.nodes.iter())
        .filter(|node| returns::is_return_statement(node))
        .collect();
    !returns.is_empty() && returns.iter().all(|node| marks.iter().any(|mark| mark.span == node.span))
}

/// The local that the call initializes as a whole (`const x = await getter()`), when it keeps no
/// reference to the value: assigned once, captured by no nested body, and read only to call `has`,
/// `get`, `keys`, `values`, `entries` or `set` on, to read `.size`, or to test `instanceof`.
pub(super) fn initialized(graph: &ControlFlowGraph, call: &FlowSite) -> Option<String> {
    let pattern = INITIALIZER.as_ref()?;
    graph.blocks().iter().find_map(|block| {
        let node = spans::node_containing(block, call.span)?;
        let statement = pattern.whole_captures(&text(node))?;
        let local = statement.get(1)?;
        (statement.get(2) == Some(call.name.as_str()) && closed_uses(graph, local)).then(|| local.to_owned())
    })
}

fn closed_uses(graph: &ControlFlowGraph, name: &str) -> bool {
    let accesses: Vec<&VariableAccess> = graph
        .blocks()
        .iter()
        .flat_map(|block| block.accesses.iter())
        .filter(|access| access.name == name)
        .collect();
    assignments(graph, name) == 1
        && accesses.iter().all(|access| access.kind != AccessKind::Capture)
        && accesses.iter().filter(|access| access.kind == AccessKind::Read).all(|read| plain_use(graph, read))
}

fn plain_use(graph: &ControlFlowGraph, read: &VariableAccess) -> bool {
    let after = following(graph, read);
    match after.as_slice() {
        [first, ..] if first == "instanceof" => true,
        [dot, member, open, ..] => dot == "." && (member == "size" || USES.contains(&member.as_str()) && open == "("),
        _ => false,
    }
}

/// How many tokens that follow a read are kept.
const FOLLOWING_TOKENS: usize = 3;

/// The texts of the tokens that follow the read in its statement, up to three.
fn following(graph: &ControlFlowGraph, read: &VariableAccess) -> Vec<String> {
    for block in graph.blocks() {
        if let Some(node) = spans::node_containing(block, read.span) {
            let mut leaves = Vec::new();
            collect(node, &mut leaves);
            if let Some(index) = leaves.iter().position(|leaf| leaf.span == read.span) {
                return leaves[index + 1..leaves.len().min(index + 1 + FOLLOWING_TOKENS)]
                    .iter()
                    .map(|leaf| leaf.fields.get(TEXT).cloned().unwrap_or_default())
                    .collect();
            }
        }
    }
    Vec::new()
}

fn collect<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.children.is_empty() {
        found.push(node);
    }
    for child in &node.children {
        collect(child, found);
    }
}

fn text(node: &SyntaxNode) -> String {
    if node.children.is_empty() {
        return node.fields.get(TEXT).cloned().unwrap_or_default();
    }
    node.children.iter().map(text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    /// A span over the offsets `start..end` of one line.
    fn span(start: usize, end: usize) -> Span {
        Span::new(1, start + 1, 1, end + 1, start, end).expect("span")
    }

    fn token(text: &str, at: usize) -> SyntaxNode {
        let mut token = SyntaxNode::leaf("token", span(at, at + 1));
        token.fields = [("text".to_owned(), text.to_owned())].into();
        token
    }

    fn node(kind: &'static str, children: Vec<SyntaxNode>) -> SyntaxNode {
        let start = children.first().map_or(0, |first| first.span.start_offset());
        let end = children.last().map_or(1, |last| last.span.end_offset());
        SyntaxNode { children: children.into(), ..SyntaxNode::leaf(kind, span(start, end)) }
    }

    /// One token at each offset from `at`.
    fn tokens(texts: &[&str], at: usize) -> Vec<SyntaxNode> {
        texts.iter().zip(at..).map(|(text, at)| token(text, at)).collect()
    }

    /// A graph of one block holding `nodes`, which reads `name` at each of `reads`.
    fn graph(nodes: Vec<SyntaxNode>, name: &str, reads: &[usize]) -> ControlFlowGraph {
        let mut block = BasicBlock::plain(0, nodes, Vec::new());
        block.accesses = reads
            .iter()
            .map(|at| VariableAccess { name: name.into(), kind: AccessKind::Read, span: span(*at, at + 1), declaration: span(1, 2) })
            .collect();
        let blocks = vec![block, BasicBlock::plain(1, Vec::new(), Vec::new())];
        ControlFlowGraph::new("lib#run(0)", span(0, 100), blocks, 0, 1).expect("graph")
    }

    fn slimmed(node: &SyntaxNode) -> SyntaxNode {
        slim(&[graph(vec![node.clone()], "x", &[])])[0].blocks()[0].nodes[0].clone()
    }

    /// What `returns` reads of `node`.
    fn returned_of(node: &SyntaxNode) -> (bool, Option<Span>) {
        (returns::is_return_statement(node), returns::value(node))
    }

    fn texts(node: &SyntaxNode) -> Vec<&str> {
        let mut leaves = Vec::new();
        collect(node, &mut leaves);
        leaves.into_iter().filter_map(|leaf| leaf.fields.get(TEXT).map(String::as_str)).collect()
    }

    #[test]
    fn the_graphs_of_a_file_share_one_text_for_equal_names() {
        let graphs = [graph(Vec::new(), "value", &[1, 2]), graph(Vec::new(), "value", &[3])];
        let slimmed = slim(&graphs);
        let texts: BTreeSet<*const u8> = slimmed.iter().flat_map(|graph| &graph.blocks()[0].accesses).map(|access| access.name.as_ptr()).collect();
        assert_eq!(texts.len(), 1);
        assert_eq!(slimmed, graphs);
    }

    #[test]
    fn a_return_keeps_its_mark_and_the_span_of_its_value() {
        let value = node("expressionSequence", tokens(&["a", "+", "b"], 1));
        let full = node("returnStatement", vec![token("return", 0), value, token(";", 4)]);
        let slim = slimmed(&full);
        assert_eq!((slim.span, returned_of(&slim)), (full.span, (true, Some(span(1, 4)))));
        assert!(texts(&slim).is_empty(), "no token is kept");
    }

    #[test]
    fn a_return_without_a_value_keeps_its_mark_alone() {
        let shapes = [
            node("returnStatement", vec![token("return", 0), token(";", 1)]),
            node("returnStatement", vec![token("return", 0)]),
            SyntaxNode::leaf("returnStatement", span(0, 1)),
            node("statement", vec![token("return", 0), token(";", 1)]),
        ];
        for full in shapes {
            assert_eq!(returned_of(&slimmed(&full)), (true, None), "{full:?}");
            assert_eq!(returned_of(&full), (true, None), "{full:?}");
        }
    }

    #[test]
    fn a_statement_that_starts_with_return_is_a_return_whatever_its_kind() {
        let full = node("statement", vec![token("return", 0), token("a", 1)]);
        assert_eq!(returned_of(&slimmed(&full)), (true, Some(span(1, 2))));
        assert_eq!(returned_of(&full), (true, Some(span(1, 2))));
    }

    #[test]
    fn any_other_node_becomes_a_leaf_with_its_span() {
        for full in [node("statement", tokens(&["a", "(", ")"], 0)), token("return", 0)] {
            assert_eq!(slimmed(&full), SyntaxNode::leaf("", full.span));
        }
    }

    #[test]
    fn the_statement_that_initializes_a_local_with_a_call_keeps_its_text_only() {
        for keyword in DECLARATIONS {
            let call = node("call", tokens(&["keys", "(", ")"], 4));
            let full = node("statement", [tokens(&[keyword, "x", "=", "await"], 0), vec![call, token(";", 7)]].concat());
            let slim = slimmed(&full);
            assert_eq!((slim.span, slim.children.len()), (full.span, 0), "one leaf, no subtree");
            assert_eq!((initialized_local(&slim), text(&slim)), (Some("x".to_owned()), text(&full)));
        }
        let other = node("statement", tokens(&["const", "x", "=", "keys", "(", "a", ")"], 0));
        assert_eq!(slimmed(&other), SyntaxNode::leaf("", other.span), "a call with an argument");
    }

    #[test]
    fn an_initializing_statement_that_reads_such_a_local_keeps_its_tokens_without_the_tree() {
        let first = node("statement", tokens(&["const", "x", "=", "f", "(", ")"], 0));
        let member = node("member", tokens(&["x", ".", "keys"], 13));
        let second = node("statement", [tokens(&["const", "y", "="], 10), vec![member, token("(", 16), token(")", 17)]].concat());
        let full = graph(vec![first, second], "x", &[13]);
        let slim = &slim(std::slice::from_ref(&full))[0];
        let kept = &slim.blocks()[0].nodes[1];
        assert!(kept.children.iter().all(|token| token.children.is_empty()), "{kept:?}");
        assert_eq!(text(kept), "consty=x.keys()");
        assert_eq!(following(slim, &full.blocks()[0].accesses[0]), [".", "keys", "("]);
    }

    #[test]
    fn a_statement_that_reads_such_a_local_keeps_the_read_and_the_tokens_after_it() {
        let initializer = node("statement", tokens(&["const", "x", "=", "f", "(", ")"], 0));
        let read = node("statement", tokens(&["use", "(", "x", ".", "has", "(", "p", ")", ")"], 10));
        let result = node("returnStatement", vec![
            token("return", 30),
            node("expressionSequence", tokens(&["x", ".", "get"], 31)),
            token("(", 34),
            token("p", 35),
        ]);
        let full = graph(vec![initializer, read, result], "x", &[12, 31]);
        let slim = &slim(std::slice::from_ref(&full))[0];
        let nodes = &slim.blocks()[0].nodes;
        assert_eq!(texts(&nodes[1]), ["x", ".", "has", "("]);
        assert_eq!(texts(&nodes[2]), ["x", ".", "get", "("]);
        assert_eq!(returned_of(&nodes[2]), returned_of(&full.blocks()[0].nodes[2]));
        for read in &full.blocks()[0].accesses {
            assert_eq!(following(slim, read), following(&full, read));
        }
    }
}
