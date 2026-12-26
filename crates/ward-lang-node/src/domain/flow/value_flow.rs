//! Whether every assignment that reaches a read of a variable gives a value that passes a test, as
//! `NodeValueFlow` and the engine's `ReachingDefinitions` decide it.

use crate::domain::syntax::{parts, text};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, Span, SyntaxNode, VariableAccess,
};
use super::BINARY_PARTS;

/// The compound assignments whose result is a number.
const NUMERIC_ASSIGNMENTS: [&str; 11] = [
    "-=", "*=", "/=", "%=", "**=", "&=", "|=", "^=", "<<=", ">>=", ">>>=",
];

/// An access of a block: the block and the index of the access in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Site {
    block: usize,
    index: usize,
}

/// The writes being followed, so that a cycle of assignments holds.
pub(super) type Visiting = HashSet<(usize, usize, Span)>;

/// The test a reaching assigned value must pass.
pub(super) type ValueTest<'a> = &'a dyn Fn(&SyntaxNode, &mut Visiting, usize) -> bool;

/// The value flow of the graphs of one unit.
pub(super) struct NodeValueFlow<'g> {
    graphs: &'g [ControlFlowGraph],
    reaching: RefCell<HashMap<usize, Rc<ReachingDefinitions>>>,
}

/// What a read of a variable depends on: where the variable is declared and which writes reach it.
pub(super) struct ReadFacts {
    pub(super) declaration: Span,
    pub(super) writes: Vec<Span>,
}

/// What one question reads: the graph, its definitions, the test and whether numbers hold.
struct Context<'c, 'g> {
    graph: &'g ControlFlowGraph,
    definitions: &'c ReachingDefinitions,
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
        let Some(used) = read_at(&definitions, graph, read.span) else {
            return false;
        };
        let context = Context {
            graph,
            definitions: &definitions,
            test,
            numbers,
        };
        let reaching = definitions.reaching(used);
        !reaching.is_empty()
            && reaching
                .iter()
                .all(|definition| holds(&context, visiting, *definition, depth))
    }

    /// The declaration of the variable `read` reads and the spans of the writes that reach it.
    pub(super) fn read_facts(&self, read: &SyntaxNode) -> Option<ReadFacts> {
        let index = self.graph_of(read.span)?;
        let graph = &self.graphs[index];
        let definitions = self.definitions(index, graph);
        let used = read_at(&definitions, graph, read.span)?;
        let writes = definitions
            .reaching(used)
            .into_iter()
            .map(|site| access(graph, site).span)
            .collect();
        Some(ReadFacts {
            declaration: access(graph, used).declaration,
            writes,
        })
    }

    fn definitions(&self, index: usize, graph: &ControlFlowGraph) -> Rc<ReachingDefinitions> {
        Rc::clone(
            self.reaching
                .borrow_mut()
                .entry(index)
                .or_insert_with(|| Rc::new(ReachingDefinitions::of(graph))),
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

fn access(graph: &ControlFlowGraph, site: Site) -> &VariableAccess {
    &graph.blocks()[site.block].accesses[site.index]
}

fn holds(
    context: &Context<'_, '_>,
    visiting: &mut Visiting,
    definition: Site,
    depth: usize,
) -> bool {
    let written = access(context.graph, definition);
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
    definition: Site,
    depth: usize,
) -> bool {
    let block = &context.graph.blocks()[definition.block];
    let written = access(context.graph, definition);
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
    definition: Site,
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
    let span = access(context.graph, definition).span;
    read_at(context.definitions, context.graph, span).is_some_and(|previous| {
        context
            .definitions
            .reaching(previous)
            .iter()
            .all(|earlier| holds(context, visiting, *earlier, depth + 1))
    })
}

/// The first read the definitions record at the start of `span`.
fn read_at(
    definitions: &ReachingDefinitions,
    graph: &ControlFlowGraph,
    span: Span,
) -> Option<Site> {
    definitions.uses.iter().copied().find(|site| {
        let used = access(graph, *site);
        used.kind == AccessKind::Read && used.span.start_offset() == span.start_offset()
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

/// The writes that reach each read and write of a graph, found at a fixed point over its blocks.
struct ReachingDefinitions {
    uses: Vec<Site>,
    reaching: HashMap<Site, Vec<Site>>,
}

impl ReachingDefinitions {
    fn of(graph: &ControlFlowGraph) -> Self {
        let writes = Writes::of(graph);
        let entry = entry_states(graph, &writes);
        let mut uses = Vec::new();
        let mut reaching = HashMap::new();
        for block in graph.blocks() {
            sweep(block, &entry[block.id], &writes, &mut uses, &mut reaching);
        }
        Self { uses, reaching }
    }

    fn reaching(&self, site: Site) -> Vec<Site> {
        self.reaching.get(&site).cloned().unwrap_or_default()
    }
}

fn sweep(
    block: &BasicBlock,
    entry: &BTreeSet<usize>,
    writes: &Writes,
    uses: &mut Vec<Site>,
    reaching: &mut HashMap<Site, Vec<Site>>,
) {
    let mut current = entry.clone();
    for (index, found) in block.accesses.iter().enumerate() {
        let site = Site {
            block: block.id,
            index,
        };
        if is_write(found) {
            reaching.insert(site, writes.reaching(&current, found));
            writes.apply(&mut current, site, found);
        } else if is_read(found) {
            uses.push(site);
            reaching.insert(site, writes.reaching(&current, found));
        }
    }
}

fn is_write(access: &VariableAccess) -> bool {
    matches!(access.kind, AccessKind::Write | AccessKind::Parameter)
}

fn is_read(access: &VariableAccess) -> bool {
    matches!(access.kind, AccessKind::Read | AccessKind::Capture)
}

/// The numbered writes of a graph, and the numbers of the writes of each variable.
struct Writes {
    sites: Vec<Site>,
    of_variable: HashMap<(String, Span), BTreeSet<usize>>,
    numbers: HashMap<Site, usize>,
}

impl Writes {
    fn of(graph: &ControlFlowGraph) -> Self {
        let mut writes = Self {
            sites: Vec::new(),
            of_variable: HashMap::new(),
            numbers: HashMap::new(),
        };
        for block in graph.blocks() {
            for (index, found) in block.accesses.iter().enumerate() {
                if is_write(found) {
                    writes.add(
                        Site {
                            block: block.id,
                            index,
                        },
                        found,
                    );
                }
            }
        }
        writes
    }

    fn add(&mut self, site: Site, access: &VariableAccess) {
        let number = self.sites.len();
        self.sites.push(site);
        self.numbers.insert(site, number);
        self.of_variable
            .entry(variable(access))
            .or_default()
            .insert(number);
    }

    fn apply(&self, current: &mut BTreeSet<usize>, site: Site, access: &VariableAccess) {
        if let Some(of_variable) = self.of_variable.get(&variable(access)) {
            current.retain(|number| !of_variable.contains(number));
        }
        current.insert(self.numbers[&site]);
    }

    fn reaching(&self, current: &BTreeSet<usize>, access: &VariableAccess) -> Vec<Site> {
        self.of_variable
            .get(&variable(access))
            .map_or_else(Vec::new, |of_variable| {
                current
                    .intersection(of_variable)
                    .map(|number| self.sites[*number])
                    .collect()
            })
    }
}

fn variable(access: &VariableAccess) -> (String, Span) {
    (access.name.clone(), access.declaration)
}

/// The writes that reach the entry of each block, iterated until no block's exit state changes.
fn entry_states(graph: &ControlFlowGraph, writes: &Writes) -> Vec<BTreeSet<usize>> {
    let count = graph.blocks().len();
    let mut predecessors = vec![Vec::new(); count];
    for block in graph.blocks() {
        for edge in &block.successors {
            predecessors[edge.target].push(block.id);
        }
    }
    let mut entry = vec![BTreeSet::new(); count];
    let mut exit = vec![BTreeSet::new(); count];
    let mut changed = true;
    while changed {
        changed = false;
        for block in graph.blocks() {
            let id = block.id;
            entry[id] = predecessors[id]
                .iter()
                .flat_map(|predecessor| exit[*predecessor].iter().copied())
                .collect();
            let result = transfer(block, &entry[id], writes);
            if result != exit[id] {
                exit[id] = result;
                changed = true;
            }
        }
    }
    entry
}

fn transfer(block: &BasicBlock, entry: &BTreeSet<usize>, writes: &Writes) -> BTreeSet<usize> {
    let mut result = entry.clone();
    for (index, found) in block.accesses.iter().enumerate() {
        if is_write(found) {
            writes.apply(
                &mut result,
                Site {
                    block: block.id,
                    index,
                },
                found,
            );
        }
    }
    result
}
