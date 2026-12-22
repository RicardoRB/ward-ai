//! Lowers every method, constructor, finalizer, operator, accessor and local function of a C# file
//! into a control-flow graph named `Type#name(arity)`. A lambda is part of the statement that
//! holds it. The variable accesses come from the file's scope analysis, and the calls, creations
//! and member reads and writes of each statement are recorded as flow sites.

mod accesses;
mod lowering;
mod sites;
mod types;

pub use sites::CSharpFlowSites;
pub use types::{base_names, local_types, member_types, method_names, simple};

use crate::domain::scopes::CSharpScopes;
use crate::domain::syntax::{OTHER_BODIES, child, children, name_text, text};
use accesses::write_ends;
use ward_analysis_engine::domain::flow::ScopedAccesses;
use lowering::BodyLowering;
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{ControlFlowLowering, ControlFlowResult};
use ward_analysis_api::domain::scope::UnitScopes;

const TYPES: &[&str] = &[
    "class_declaration",
    "struct_declaration",
    "record_declaration",
    "interface_declaration",
    "enum_declaration",
];
const BODIES: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "finalizer_declaration",
    "operator_declaration",
    "local_function_declaration",
    "accessor_declaration",
];

/// The control-flow lowering of C# files.
#[derive(Debug, Default, Clone, Copy)]
pub struct CSharpControlFlow;

/// What every body of the file shares.
struct Flow {
    scopes: UnitScopes,
    write_ends: HashMap<usize, usize>,
}

impl ControlFlowLowering for CSharpControlFlow {
    fn lower(&self, _unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult {
        let mut ends = HashMap::new();
        write_ends(tree, &mut ends);
        let flow = Flow {
            scopes: CSharpScopes::of(tree),
            write_ends: ends,
        };
        let mut graphs = Vec::new();
        visit(tree, &Enclosing::default(), &flow, &mut graphs);
        ControlFlowResult {
            graphs,
            failures: Vec::new(),
        }
    }
}

/// The type around a node: its name chain and the types its members write.
#[derive(Default)]
struct Enclosing {
    scope: String,
    members: HashMap<String, String>,
    methods: HashSet<String>,
}

impl Enclosing {
    fn inside(&self, declaration: &SyntaxNode) -> Self {
        let name = name_text(declaration);
        let scope = if self.scope.is_empty() { name } else { format!("{}.{name}", self.scope) };
        Self { scope, members: member_types(declaration), methods: method_names(declaration) }
    }
}

fn visit(node: &SyntaxNode, owner: &Enclosing, flow: &Flow, graphs: &mut Vec<ControlFlowGraph>) {
    let inner = TYPES.contains(&node.kind.as_str()).then(|| owner.inside(node));
    let owner = inner.as_ref().unwrap_or(owner);
    if BODIES.contains(&node.kind.as_str())
        && let Some(block) = body(node)
        && let Some(graph) = lower_body(&graph_name(&owner.scope, node), owner, node, block, flow)
    {
        graphs.push(graph);
    }
    if inner.is_some() {
        graphs.extend(base_names(node).iter().filter_map(|base| supertype_mark(&owner.scope, base, node.span)));
    }
    for c in &node.children {
        visit(c, owner, flow, graphs);
    }
}

/// An empty graph that records that the type `scope` derives from `base`, which is how a taint run
/// knows the implementors of a receiver's type.
fn supertype_mark(scope: &str, base: &str, span: Span) -> Option<ControlFlowGraph> {
    let blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
    ControlFlowGraph::new(format!("{scope}#ward:super:{base}"), span, blocks, 0, 1).ok()
}

fn lower_body(
    name: &str,
    enclosing: &Enclosing,
    owner: &SyntaxNode,
    block: &SyntaxNode,
    flow: &Flow,
) -> Option<ControlFlowGraph> {
    let parameters = child(owner, "parameter_list");
    let mut found = Vec::new();
    nested(block, &mut found);
    let accesses = ScopedAccesses::new(&flow.scopes, owner.span, found, flow.write_ends.clone());
    let sites = CSharpFlowSites::new(local_types(parameters, block, &enclosing.members))
        .within(&enclosing.scope, &enclosing.methods);
    let entry = parameters
        .map(|list| ScopedAccesses::parameters(&flow.scopes, &list.span))
        .unwrap_or_default();
    BodyLowering::new(Box::new(accesses), Box::new(sites)).lower(name, entry, block, owner.span)
}

/// The spans of the functions and types inside a body, which are bodies of their own.
fn nested(node: &SyntaxNode, found: &mut Vec<Span>) {
    if OTHER_BODIES.contains(&node.kind.as_str()) {
        found.push(node.span);
    } else {
        for c in &node.children {
            nested(c, found);
        }
    }
}

fn body(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let kind = if node.kind == "accessor_declaration" { "accessor_body" } else { "method_body" };
    // A method whose body is `;` (of an interface, abstract or extern) has no code to read, and a
    // graph of it would take a call away from its implementor.
    let empty = |b: &SyntaxNode| b.children.is_empty() || node.kind == "method_declaration" && text(b) == ";";
    child(node, kind).filter(|b| !empty(b))
}

fn graph_name(owner: &str, node: &SyntaxNode) -> String {
    let name = match node.kind.as_str() {
        "constructor_declaration" => ".ctor".to_owned(),
        "finalizer_declaration" => ".finalizer".to_owned(),
        "operator_declaration" => ".operator".to_owned(),
        "accessor_declaration" => {
            let keyword = child(node, "accessor_keyword").map(text);
            format!(".{}", keyword.as_deref().unwrap_or("accessor"))
        }
        "local_function_declaration" => name_text(node),
        _ => child(node, "member_name").map(text).unwrap_or_default(),
    };
    let arity = child(node, "parameter_list").map_or(0, |list| children(list, "parameter").count());
    let prefix = if owner.is_empty() { String::new() } else { format!("{owner}#") };
    format!("{prefix}{name}({arity})")
}
