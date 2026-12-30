//! What the flow checks share, as `NodeFlow`, `SuperCalls`, `LeafText` and `NodeKinds` give it:
//! the graph of a body, whether its end is reachable, the `super(...)` calls and the derived
//! class constructors.

use std::collections::{HashSet, VecDeque};
use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowEdgeKind, SyntaxNode};
use ward_analysis_engine::domain::check::UnitViews;

/// Nested functions, accessors, methods and classes: their returns belong to them.
pub(super) const NESTED_BODIES: [&str; 10] = [
    "functionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "methodDefinition",
    "propertyAssignment",
    "propertyMemberDeclaration",
    "constructorDeclaration",
    "getAccessor",
    "setAccessor",
    "classDeclaration",
];

/// The graphs a check reads, empty when the unit has no flow view.
pub(super) fn graphs_of(views: &UnitViews) -> &[ControlFlowGraph] {
    views.flow.as_ref().map_or(&[][..], |flow| &flow.graphs[..])
}

/// The graph of the body of `owner`, found by the span of its function node.
pub(super) fn graph_of<'g>(
    graphs: &'g [ControlFlowGraph],
    owner: &SyntaxNode,
) -> Option<&'g ControlFlowGraph> {
    graphs.iter().find(|graph| graph.span() == owner.span)
}

/// Whether the end of the body can be reached without a return or a throw.
pub(super) fn falls_off_end(graph: &ControlFlowGraph) -> bool {
    reachable(graph)
        .into_iter()
        .any(|block| !ends_in_jump(block) && leads_to(block, graph.exit()))
}

/// Whether `block` has an edge other than an exception to `target`.
fn leads_to(block: &BasicBlock, target: usize) -> bool {
    block
        .successors
        .iter()
        .any(|edge| edge.target == target && edge.kind != FlowEdgeKind::Exception)
}

/// Whether the last node of `block` returns or throws.
fn ends_in_jump(block: &BasicBlock) -> bool {
    block
        .nodes
        .last()
        .is_some_and(|last| matches!(last.kind.as_str(), "returnStatement" | "throwStatement"))
}

/// The blocks reachable from the entry without exception edges, in discovery order.
fn reachable(graph: &ControlFlowGraph) -> Vec<&BasicBlock> {
    let mut found = Vec::new();
    let mut seen = HashSet::from([graph.entry()]);
    let mut work = VecDeque::from([graph.entry()]);
    while let Some(id) = work.pop_front() {
        let block = &graph.blocks()[id];
        if block.id == graph.exit() {
            continue;
        }
        found.push(block);
        for edge in &block.successors {
            if edge.kind != FlowEdgeKind::Exception && seen.insert(edge.target) {
                work.push_back(edge.target);
            }
        }
    }
    found
}

/// The `returnStatement` nodes of `nodes`, outside nested bodies.
pub(super) fn returns_in<'t>(nodes: &'t [SyntaxNode], found: &mut Vec<&'t SyntaxNode>) {
    for node in nodes {
        if node.kind == "returnStatement" {
            found.push(node);
        }
        if !NESTED_BODIES.contains(&node.kind.as_str()) {
            returns_in(&node.children, found);
        }
    }
}

/// The text of the leaves below a node, in order; a leaf's own text is its text.
pub(super) fn leaf_text(node: &SyntaxNode) -> String {
    if node.children.is_empty() {
        return node.fields.get("text").cloned().unwrap_or_default();
    }
    node.children.iter().map(leaf_text).collect()
}

/// The first node down the first children of `node`.
pub(super) fn first_leaf(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while let Some(first) = current.children.first() {
        current = first;
    }
    current
}

/// The `super(...)` calls within `node`, in source order.
pub(super) fn super_calls(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_super_calls(node, &mut found);
    found
}

/// A call of the super keyword itself, with arguments. `super.add(x)` calls a method of the base
/// and is none.
pub(super) fn is_super_call(node: &SyntaxNode) -> bool {
    node.kind == "singleExpression"
        && node.children.first().is_some_and(is_super_keyword)
        && node.children.iter().any(|child| child.kind == "arguments")
}

/// Whether the node is the `super` keyword alone, perhaps with type arguments.
pub(super) fn is_super_keyword(node: &SyntaxNode) -> bool {
    match node.children.as_slice() {
        [] => node.kind == "'super'",
        [only] => is_super_keyword(only),
        [callee, types] => types.kind == "typeArguments" && is_super_keyword(callee),
        _ => false,
    }
}

fn collect_super_calls<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    if is_super_call(node) {
        found.push(node);
    }
    for child in &node.children {
        collect_super_calls(child, found);
    }
}

/// A class declaration, or a class expression in either grammar's shape.
pub(in crate::domain::checks) fn is_class(node: &SyntaxNode) -> bool {
    node.kind == "classDeclaration"
        || node.kind == "singleExpression"
        && node.children.iter().any(|child| child.kind == "'class'")
}

/// A class extends a base when its heritage has an extends clause, or its tail has `extends`.
pub(super) fn extends_something(node: &SyntaxNode) -> bool {
    node.children.iter().any(|child| {
        child.kind == "classHeritage" && has_child(child, "classExtendsClause")
            || child.kind == "classTail" && has_child(child, "'extends'")
    })
}

/// Whether `node` has a direct child of `kind`.
pub(super) fn has_child(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|child| child.kind == kind)
}

/// A constructor declaration, or a method named `constructor`.
pub(super) fn is_constructor(node: &SyntaxNode) -> bool {
    node.kind == "constructorDeclaration"
        || node.kind == "methodDefinition"
        && node.children.iter().any(|child| {
            child.kind == "classElementName"
                && first_leaf(child).fields.get("text").map(String::as_str)
                == Some("constructor")
        })
}
