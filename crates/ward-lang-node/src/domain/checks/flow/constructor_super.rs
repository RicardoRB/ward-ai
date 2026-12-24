//! The `super(...)` calls of derived class constructors, like ESLint `constructor-super` and
//! `no-this-before-super`.

use super::support::{
    extends_something, graph_of, graphs_of, is_class, is_constructor, is_super_call,
    is_super_keyword, leaf_text, super_calls,
};
use std::collections::{HashSet, VecDeque};
use ward_analysis_api::domain::ir::{
    BasicBlock, ControlFlowGraph, FlowEdgeKind, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews};
use ward_analysis_engine::domain::rule::RuleMatch;

/// Bodies whose `this` is not the constructor's own.
const NESTED_SCOPES: [&str; 10] = [
    "functionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "methodDefinition",
    "constructorDeclaration",
    "propertyMemberDeclaration",
    "getAccessor",
    "setAccessor",
    "classDeclaration",
    "classExpression",
];

/// Collects every constructor of a class that extends a base; with `bodied`, only those with a
/// body, since an overload signature or an ambient constructor never runs.
fn derived_constructors<'t>(
    node: &'t SyntaxNode,
    derived: bool,
    bodied: bool,
    found: &mut Vec<&'t SyntaxNode>,
) {
    let in_derived = if is_class(node) {
        extends_something(node)
    } else {
        derived
    };
    let body = !bodied || node.children.iter().any(|child| child.kind == "functionBody");
    if in_derived && is_constructor(node) && body {
        found.push(node);
    }
    for child in &node.children {
        derived_constructors(child, in_derived, bodied, found);
    }
}

/// The key a node keeps in an insertion-ordered set: equal nodes have equal spans and kinds.
fn key(node: &SyntaxNode) -> (Span, String) {
    (node.span, node.kind.to_string())
}

/// Adds `node` to `out` unless an equal node is already there.
fn add_once<'t>(
    node: &'t SyntaxNode,
    out: &mut Vec<&'t SyntaxNode>,
    keys: &mut HashSet<(Span, String)>,
) {
    if keys.insert(key(node)) {
        out.push(node);
    }
}

/// Reports a derived constructor that can return without calling `super(...)`, at its head, and
/// each `super(...)` call that a path reaches after another, with the duplicate message. Without a
/// graph, a constructor with no `super(...)` call at all is reported.
pub struct NodeConstructorSuperCheck {
    message: String,
    duplicate_message: String,
}

/// What the paths of a constructor show: one returns uncalled, and the calls made twice.
struct Paths<'g> {
    missing: bool,
    duplicates: Vec<&'g SyntaxNode>,
}

impl NodeConstructorSuperCheck {
    /// The check with the message of a missing call and that of a duplicate one.
    #[must_use]
    pub const fn new(message: String, duplicate_message: String) -> Self {
        Self {
            message,
            duplicate_message,
        }
    }

    fn found(&self, root: &SyntaxNode, graphs: &[ControlFlowGraph]) -> Vec<RuleMatch> {
        let mut constructors = Vec::new();
        derived_constructors(root, false, true, &mut constructors);
        let mut found = Vec::new();
        for constructor in constructors {
            self.check_constructor(constructor, graphs, &mut found);
        }
        found
    }

    fn check_constructor(
        &self,
        constructor: &SyntaxNode,
        graphs: &[ControlFlowGraph],
        found: &mut Vec<RuleMatch>,
    ) {
        let Some(graph) = graph_of(graphs, constructor) else {
            if super_calls(constructor).is_empty() {
                found.push(RuleMatch::at(constructor.span, self.message.clone()));
            }
            return;
        };
        let paths = paths(graph);
        if paths.missing {
            found.push(RuleMatch::at(constructor.span, self.message.clone()));
        }
        for duplicate in paths.duplicates {
            found.push(RuleMatch::at(
                duplicate.span,
                self.duplicate_message.clone(),
            ));
        }
    }
}

fn paths(graph: &ControlFlowGraph) -> Paths<'_> {
    let mut missing = false;
    let mut duplicates = Vec::new();
    let mut keys = HashSet::new();
    let mut seen = HashSet::new();
    let mut work = VecDeque::from([(graph.entry(), false)]);
    while let Some(state) = work.pop_front() {
        if !seen.insert(state) {
            continue;
        }
        let block = &graph.blocks()[state.0];
        let called = call_block(block, state.1, &mut duplicates, &mut keys);
        missing |= leave_block(graph, block, called, &mut work);
    }
    Paths {
        missing,
        duplicates,
    }
}

fn call_block<'g>(
    block: &'g BasicBlock,
    start_called: bool,
    duplicates: &mut Vec<&'g SyntaxNode>,
    keys: &mut HashSet<(Span, String)>,
) -> bool {
    let mut called = start_called;
    for node in block.nodes.iter() {
        for call in super_calls(node) {
            if called {
                add_once(call, duplicates, keys);
            }
            called = true;
        }
    }
    called
}

fn leave_block(
    graph: &ControlFlowGraph,
    block: &BasicBlock,
    called: bool,
    work: &mut VecDeque<(usize, bool)>,
) -> bool {
    let mut missing = false;
    for edge in &block.successors {
        if edge.kind == FlowEdgeKind::Exception {
            continue;
        }
        if edge.target == graph.exit() {
            missing |= !called;
        } else {
            work.push_back((edge.target, called));
        }
    }
    missing
}

impl RuleCheck for NodeConstructorSuperCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        self.found(root, &[])
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        self.found(root, graphs_of(views))
    }
}

/// Reports each `this` or `super` a path of a derived constructor reaches before `super(...)`.
/// Without a graph it reports nothing.
pub struct NodeThisBeforeSuperCheck {
    message: String,
}

impl NodeThisBeforeSuperCheck {
    /// The check with the message of each finding.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn found(&self, root: &SyntaxNode, graphs: &[ControlFlowGraph]) -> Vec<RuleMatch> {
        let mut constructors = Vec::new();
        derived_constructors(root, false, false, &mut constructors);
        let mut found = Vec::new();
        for constructor in constructors {
            if let Some(graph) = graph_of(graphs, constructor) {
                for early in before_super(graph) {
                    found.push(RuleMatch::at(early.span, self.message.clone()));
                }
            }
        }
        found
    }
}

fn before_super(graph: &ControlFlowGraph) -> Vec<&SyntaxNode> {
    let mut early = Vec::new();
    let mut keys = HashSet::new();
    let mut seen = HashSet::new();
    let mut work = VecDeque::from([(graph.entry(), false)]);
    while let Some(state) = work.pop_front() {
        if !seen.insert(state) {
            continue;
        }
        let block = &graph.blocks()[state.0];
        let called = run_block(block, state.1, &mut early, &mut keys);
        for edge in &block.successors {
            if edge.kind != FlowEdgeKind::Exception && edge.target != graph.exit() {
                work.push_back((edge.target, called));
            }
        }
    }
    early
}

fn run_block<'g>(
    block: &'g BasicBlock,
    start_called: bool,
    early: &mut Vec<&'g SyntaxNode>,
    keys: &mut HashSet<(Span, String)>,
) -> bool {
    let mut called = start_called;
    for node in block.nodes.iter() {
        called = scan(node, called, early, keys);
    }
    called
}

/// Collects the `this` and `super` tokens that may run before a `super()` call in `node`, and
/// says whether `super()` has run after it. The operands of a comma expression run in source
/// order; any other node keeps the reading that any of its tokens may run first.
fn scan<'g>(
    node: &'g SyntaxNode,
    called: bool,
    out: &mut Vec<&'g SyntaxNode>,
    keys: &mut HashSet<(Span, String)>,
) -> bool {
    if called {
        return true;
    }
    if NESTED_SCOPES.contains(&node.kind.as_str()) {
        return !super_calls(node).is_empty();
    }
    if node.children.is_empty() {
        let text = leaf_text(node);
        if text == "this" || text == "super" {
            add_once(node, out, keys);
        }
        return false;
    }
    let after_children = if node.kind == "expressionSequence" {
        node.children.iter().fold(false, |done, child| scan(child, done, out, keys))
    } else {
        any_child(node, out, keys)
    };
    after_children || is_super_call(node)
}

fn any_child<'g>(
    node: &'g SyntaxNode,
    out: &mut Vec<&'g SyntaxNode>,
    keys: &mut HashSet<(Span, String)>,
) -> bool {
    let call = node.children.iter().any(|child| child.kind == "arguments");
    let mut called = false;
    for child in &node.children {
        if !(call && is_super_keyword(child)) {
            called |= scan(child, false, out, keys);
        }
    }
    called
}

impl RuleCheck for NodeThisBeforeSuperCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        self.found(root, &[])
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        self.found(root, graphs_of(views))
    }
}
