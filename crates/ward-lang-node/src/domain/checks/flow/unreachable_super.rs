//! Reports derived constructors that use `this` before `super(...)`, call it twice or return
//! without it on some path, like Biome `noUnreachableSuper`.

use super::support::{graphs_of, has_child};
use std::collections::{HashMap, VecDeque};
use ward_analysis_api::domain::ir::{
    BasicBlock, ControlFlowGraph, FlowEdgeKind, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews};
use ward_analysis_engine::domain::rule::RuleMatch;

/// Reports a constructor of a class declaration that extends a base when its graph lets a path
/// read `this` before `super(...)`, call `super(...)` twice, or reach the end without it. It
/// needs the graphs: without a flow view it reports nothing.
pub struct BiomeUnreachableSuperCheck {
    message: String,
}

impl BiomeUnreachableSuperCheck {
    /// The check with the message of each finding.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn found(&self, root: &SyntaxNode, graphs: &[ControlFlowGraph]) -> Vec<RuleMatch> {
        let by_span: HashMap<Span, &ControlFlowGraph> =
            graphs.iter().map(|graph| (graph.span(), graph)).collect();
        let mut constructors = Vec::new();
        let mut ancestors = Vec::new();
        visit(root, &mut ancestors, &mut constructors);
        let mut found: Vec<RuleMatch> = constructors
            .into_iter()
            .filter(|constructor| {
                by_span
                    .get(&constructor.span)
                    .is_some_and(|graph| SuperCallFlow::misses(graph))
            })
            .map(|constructor| RuleMatch::at(constructor.span, self.message.clone()))
            .collect();
        found.sort_by_key(|found| found.span.map_or(0, |span| span.start_offset()));
        found
    }
}

/// Collects the constructors of derived class declarations, with the ancestors of each node.
fn visit<'t>(
    node: &'t SyntaxNode,
    ancestors: &mut Vec<&'t SyntaxNode>,
    found: &mut Vec<&'t SyntaxNode>,
) {
    if matches!(
        node.kind.as_str(),
        "constructorDeclaration" | "methodDefinition"
    ) && is_constructor(node)
        && derived(ancestors)
    {
        found.push(node);
    }
    ancestors.push(node);
    for child in &node.children {
        visit(child, ancestors, found);
    }
    ancestors.pop();
}

fn is_constructor(node: &SyntaxNode) -> bool {
    node.kind == "constructorDeclaration"
        || node
            .children
            .iter()
            .any(|child| child.kind == "classElementName" && text(child) == "constructor")
}

/// The nearest class declaration around the node extends a base.
fn derived(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rev()
        .find(|node| node.kind == "classDeclaration")
        .is_some_and(|class| class.children.iter().any(extends_clause))
}

fn extends_clause(part: &SyntaxNode) -> bool {
    part.kind == "classHeritage" && has_child(part, "classExtendsClause")
        || part.kind == "classTail" && has_child(part, "'extends'")
}

/// The text of the leaves below `node` that have a text and are not comments.
fn text(node: &SyntaxNode) -> String {
    if node.children.is_empty() {
        if node.kind == "comment" {
            return String::new();
        }
        return node.fields.get("text").cloned().unwrap_or_default();
    }
    node.children.iter().map(text).collect()
}

impl RuleCheck for BiomeUnreachableSuperCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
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

/// The `super(...)` state along the paths of a constructor graph, as two bits a block can enter
/// with: not called yet, and called.
struct SuperCallFlow;

/// The bodies whose `this` and `super` are not the constructor's own.
const NESTED: [&str; 7] = [
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "functionDeclaration",
    "constructorDeclaration",
    "methodDefinition",
    "propertyMemberDeclaration",
    "classDeclaration",
];
const NOT_CALLED: u8 = 1;
const CALLED: u8 = 2;

/// What a `super(...)` call or a `this` does to the state.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Event {
    Super,
    This,
}

impl SuperCallFlow {
    /// Whether a path reads `this` before `super(...)`, calls it twice, or ends without it.
    fn misses(graph: &ControlFlowGraph) -> bool {
        let mut entering: HashMap<usize, u8> = HashMap::from([(graph.entry(), NOT_CALLED)]);
        let blocks: HashMap<usize, &BasicBlock> = graph
            .blocks()
            .iter()
            .map(|block| (block.id, block))
            .collect();
        let mut pending = VecDeque::from([graph.entry()]);
        let mut violation = false;
        while let Some(id) = pending.pop_front() {
            let block = blocks[&id];
            let (broken, state) = run(block, entering[&id]);
            violation |= broken;
            propagate(block, state, &mut entering, &mut pending);
        }
        let ends_uncalled = entering.get(&graph.exit()).copied().unwrap_or(0) & NOT_CALLED != 0;
        violation || ends_uncalled
    }
}

fn run(block: &BasicBlock, entry: u8) -> (bool, u8) {
    let mut violation = false;
    let mut state = entry;
    for node in block.nodes.iter() {
        let mut events = Vec::new();
        events_of(node, &mut events);
        for event in events {
            violation |= breaks(event, state);
            if event == Event::Super {
                state = CALLED;
            }
        }
    }
    (violation, state)
}

fn breaks(event: Event, state: u8) -> bool {
    match event {
        Event::This => state & NOT_CALLED != 0,
        Event::Super => state & CALLED != 0,
    }
}

fn propagate(
    block: &BasicBlock,
    state: u8,
    entering: &mut HashMap<usize, u8>,
    pending: &mut VecDeque<usize>,
) {
    for edge in &block.successors {
        if matches!(
            edge.kind,
            FlowEdgeKind::Normal | FlowEdgeKind::True | FlowEdgeKind::False
        ) {
            let before = entering.get(&edge.target).copied().unwrap_or(0);
            let merged = before | state;
            if merged != before {
                entering.insert(edge.target, merged);
                pending.push_back(edge.target);
            }
        }
    }
}

/// The events of `node` in post-order, outside nested bodies.
fn events_of(node: &SyntaxNode, events: &mut Vec<Event>) {
    if NESTED.contains(&node.kind.as_str()) {
        return;
    }
    for child in &node.children {
        events_of(child, events);
    }
    if is_super_call(node) {
        events.push(Event::Super);
    } else if is_keyword(node, "this") {
        events.push(Event::This);
    }
}

fn is_super_call(node: &SyntaxNode) -> bool {
    node.kind == "singleExpression"
        && node.children.len() == 2
        && node.children[1].kind == "arguments"
        && is_keyword(&node.children[0], "super")
}

fn is_keyword(node: &SyntaxNode, keyword: &str) -> bool {
    node.kind == "singleExpression" && node.children.len() == 1 && text(node) == keyword
}
