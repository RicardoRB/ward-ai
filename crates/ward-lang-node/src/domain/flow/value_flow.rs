//! Whether every assignment that reaches a read of a variable gives a value that passes a test, as
//! `NodeValueFlow` decides it over the engine's `ReachingDefinitions`.

use crate::domain::syntax::{parts, text};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use ward_analysis_api::domain::ir::{AccessKind, ControlFlowGraph, Span, SyntaxNode};
use ward_analysis_engine::domain::flow::{AccessSite, ReachingDefinitions};
use super::BINARY_PARTS;

/// The compound assignments whose result is a number.
const NUMERIC_ASSIGNMENTS: [&str; 11] = [
    "-=", "*=", "/=", "%=", "**=", "&=", "|=", "^=", "<<=", ">>=", ">>>=",
];

/// The writes being followed, so that a cycle of assignments holds.
pub(super) type Visiting = HashSet<(usize, usize, Span)>;

/// The test a reaching assigned value must pass.
pub(super) type ValueTest<'a> = &'a dyn Fn(&SyntaxNode, &mut Visiting, usize) -> bool;

/// The value flow of the graphs of one unit.
pub(super) struct NodeValueFlow<'g> {
    graphs: &'g [ControlFlowGraph],
    reaching: RefCell<HashMap<usize, Rc<Definitions>>>,
}

/// The reaching definitions of one graph, and its reads by where they start.
struct Definitions {
    reaching: ReachingDefinitions,
    /// The number of the first read that starts at each offset.
    reads: HashMap<usize, usize>,
}

impl Definitions {
    fn of(graph: &ControlFlowGraph) -> Self {
        let reaching = ReachingDefinitions::of(graph);
        let mut reads = HashMap::new();
        for (number, site) in reaching.uses().iter().enumerate() {
            if site.access.kind == AccessKind::Read {
                reads.entry(site.access.span.start_offset()).or_insert(number);
            }
        }
        Self { reaching, reads }
    }

    /// The first read the definitions record at the start of `span`.
    fn read_at(&self, span: Span) -> Option<&AccessSite> {
        self.reads.get(&span.start_offset()).map(|number| &self.reaching.uses()[*number])
    }
}

/// What a read of a variable depends on: where the variable is declared and which writes reach it.
pub(super) struct ReadFacts {
    pub(super) declaration: Span,
    pub(super) writes: Vec<Span>,
}

/// What one question reads: the graph, its definitions, the test and whether numbers hold.
struct Context<'c, 'g> {
    graph: &'g ControlFlowGraph,
    definitions: &'c Definitions,
    test: ValueTest<'c>,
    numbers: bool,
}

impl<'g> NodeValueFlow<'g> {
    /// The value flow over `graphs`.
    pub(super) fn new(graphs: &'g [ControlFlowGraph]) -> Self {
        Self {
            graphs,
            reaching: RefCell::new(HashMap::new()),
        }
    }

    /// Whether `read` is a read some writes reach, each of which passes `test`; with `numbers`, a
    /// numeric compound assignment passes too.
    pub(super) fn all_assigned(
        &self,
        read: &SyntaxNode,
        visiting: &mut Visiting,
        depth: usize,
        test: ValueTest<'_>,
        numbers: bool,
    ) -> bool {
        let Some(index) = self.graph_of(read.span) else {
            return false;
        };
        let graph = &self.graphs[index];
        let definitions = self.definitions(index, graph);
        let Some(used) = definitions.read_at(read.span) else {
            return false;
        };
        let context = Context {
            graph,
            definitions: &definitions,
            test,
            numbers,
        };
        let mut reaching = definitions.reaching.reaching(used).peekable();
        reaching.peek().is_some() && reaching.all(|definition| holds(&context, visiting, definition, depth))
    }

    /// The declaration of the variable `read` reads and the spans of the writes that reach it.
    pub(super) fn read_facts(&self, read: &SyntaxNode) -> Option<ReadFacts> {
        let index = self.graph_of(read.span)?;
        let graph = &self.graphs[index];
        let definitions = self.definitions(index, graph);
        let used = definitions.read_at(read.span)?;
        let writes = definitions.reaching.reaching(used).map(|site| site.access.span).collect();
        Some(ReadFacts {
            declaration: used.access.declaration,
            writes,
        })
    }

    fn definitions(&self, index: usize, graph: &ControlFlowGraph) -> Rc<Definitions> {
        Rc::clone(
            self.reaching
                .borrow_mut()
                .entry(index)
                .or_insert_with(|| Rc::new(Definitions::of(graph))),
        )
    }

    /// The innermost graph whose span contains `span`.
    fn graph_of(&self, span: Span) -> Option<usize> {
        let mut best: Option<usize> = None;
        for (index, graph) in self.graphs.iter().enumerate() {
            let inner = best.is_none_or(|found| contains(self.graphs[found].span(), graph.span()));
            if contains(graph.span(), span) && inner {
                best = Some(index);
            }
        }
        best
    }
}

fn holds(
    context: &Context<'_, '_>,
    visiting: &mut Visiting,
    definition: &AccessSite,
    depth: usize,
) -> bool {
    let written = &definition.access;
    if written.kind != AccessKind::Write {
        return false;
    }
    let key = (definition.block, definition.index, written.span);
    if !visiting.insert(key) {
        return true;
    }
    let result = write_holds(context, visiting, definition, depth);
    visiting.remove(&key);
    result
}

fn write_holds(
    context: &Context<'_, '_>,
    visiting: &mut Visiting,
    definition: &AccessSite,
    depth: usize,
) -> bool {
    let block = &context.graph.blocks()[definition.block];
    let written = &definition.access;
    for statement in block.nodes.iter() {
        if contains(statement.span, written.span) {
            return assigned(statement, &written.name, written.span)
                .is_some_and(|value| value_holds(context, visiting, definition, &value, depth));
        }
    }
    false
}

/// The operator and the value of an assignment.
struct Assigned<'t> {
    operator: String,
    value: &'t SyntaxNode,
}

fn value_holds(
    context: &Context<'_, '_>,
    visiting: &mut Visiting,
    definition: &AccessSite,
    assigned: &Assigned<'_>,
    depth: usize,
) -> bool {
    if context.numbers && NUMERIC_ASSIGNMENTS.contains(&assigned.operator.as_str()) {
        return true;
    }
    if !(context.test)(assigned.value, visiting, depth + 1) {
        return false;
    }
    if assigned.operator != "+=" {
        return assigned.operator == "=";
    }
    let definitions = context.definitions;
    definitions.read_at(definition.access.span).is_some_and(|previous| {
        definitions
            .reaching
            .reaching(previous)
            .all(|earlier| holds(context, visiting, earlier, depth + 1))
    })
}

/// The assignment of `name` at `at` within `statement`, searched down the children that hold it.
fn assigned<'t>(statement: &'t SyntaxNode, name: &str, at: Span) -> Option<Assigned<'t>> {
    let inner = parts(statement);
    if statement.kind == "variableDeclaration"
        && inner.len() >= BINARY_PARTS
        && text(inner[0]) == name
        && text(inner[inner.len() - 2]) == "="
    {
        return Some(Assigned {
            operator: "=".to_owned(),
            value: inner[inner.len() - 1],
        });
    }
    if statement.kind == "singleExpression"
        && inner.len() == BINARY_PARTS
        && text(inner[0]) == name
        && inner[0].span.start_offset() == at.start_offset()
    {
        return Some(Assigned {
            operator: text(inner[1]),
            value: inner[2],
        });
    }
    statement
        .children
        .iter()
        .filter(|child| contains(child.span, at))
        .find_map(|child| assigned(child, name, at))
}

fn contains(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}
