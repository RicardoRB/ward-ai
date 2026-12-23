//! The backward half of the null data-flow: at each point, the variables that every path from
//! there dereferences, or passes to a parameter, returns or stores where a value that is not null
//! is required, before they are written again, with the places where that first happens. Paths
//! that end in a `throw` and the edges that statements take when they throw do not count.

use super::events::{Kind, NullEvent};
use super::solved::{Needs, NullGraph};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{BasicBlock, FlowEdge, FlowEdgeKind, Span};
use ward_analysis_engine::domain::check::text;

/// Why a place needs a value that is not null.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Use {
    /// A dereference.
    Plain,
    /// An argument for a parameter that must not be null.
    Parameter,
    /// A return from a method that must not return null.
    Return,
    /// A store into a field that must not be null.
    Field,
}

/// A place that needs a value that is not null: the expression, why, and its block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Site {
    /// The expression.
    pub at: Span,
    /// Why it needs it.
    pub need: Use,
    /// The block it is in.
    pub block: usize,
}

/// What is dereferenced on every path from a point.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Fact {
    /// Whether the point has no path to the end, so any variable counts.
    pub everything: bool,
    /// The places per variable.
    pub sites: BTreeMap<Span, BTreeSet<Site>>,
}

impl Fact {
    const fn top() -> Self {
        Self {
            everything: true,
            sites: BTreeMap::new(),
        }
    }

    /// Whether the variable is dereferenced on every path.
    pub(super) fn has(&self, variable: Span) -> bool {
        self.sites.contains_key(&variable)
    }
}

/// The solved backward data-flow of one body.
pub(super) struct Backward {
    /// Whether every normal path from a block ends in a `throw`, by block.
    throwing: Vec<bool>,
    entries: BTreeMap<usize, Fact>,
    points: BTreeMap<usize, Vec<Fact>>,
}

impl Backward {
    /// Solves the data-flow of `graph`, whose required uses `needs` tells.
    pub(super) fn solve(graph: &NullGraph<'_>, needs: &Needs<'_>) -> Self {
        let mut solved = Self {
            throwing: throwing_blocks(graph),
            entries: BTreeMap::new(),
            points: BTreeMap::new(),
        };
        let blocks = graph.graph.blocks();
        let mut changed = true;
        while changed {
            changed = false;
            for block in blocks.iter().rev() {
                let start = solved.start(graph, needs, block);
                if solved.entries.get(&block.id) != Some(&start) {
                    solved.entries.insert(block.id, start);
                    changed = true;
                }
            }
        }
        for block in blocks {
            solved.walk(graph, needs, block);
        }
        solved
    }

    /// The fact at the start of `block`.
    pub(super) fn in_fact(&self, block: usize) -> Fact {
        self.entries.get(&block).cloned().unwrap_or_else(Fact::top)
    }

    /// The fact before event `index` of `block`; the last index is the end.
    pub(super) fn before(&self, block: usize, index: usize) -> Fact {
        self.points
            .get(&block)
            .and_then(|facts| facts.get(index))
            .cloned()
            .unwrap_or_else(Fact::top)
    }

    fn out(&self, graph: &NullGraph<'_>, block: &BasicBlock) -> Fact {
        if graph.never.contains(&block.id) {
            return Fact::top();
        }
        let edges: Vec<(&FlowEdge, Option<Span>)> = block
            .successors
            .iter()
            .filter(|edge| edge.kind != FlowEdgeKind::Exception)
            .map(|edge| (edge, non_null_on(graph, block.id, edge.kind)))
            .collect();
        let mut met = edges
            .iter()
            .map(|(edge, _)| self.in_fact(edge.target))
            .reduce(|met, next| meet(&met, &next))
            .unwrap_or_else(|| ending(block));
        // A null test sends a value that is null only along its other edge, so what this edge
        // dereferences does not make a null value certain to be dereferenced: a guard that throws
        // for null leaves nothing for a null value to dereference. Whether the other edges throw
        // is a property of the graph, not of the facts solved so far, so the facts only shrink
        // from pass to pass and the solution settles.
        let guarded: BTreeSet<Span> = edges.iter().filter_map(|(_, variable)| *variable).collect();
        for variable in guarded {
            let mut null_side = edges
                .iter()
                .filter(|(_, tested)| *tested != Some(variable))
                .map(|(edge, _)| edge.target)
                .peekable();
            if null_side.peek().is_some() && null_side.all(|target| self.throwing[target]) {
                met.sites.remove(&variable);
            }
        }
        met
    }

    /// The fact at the start of `block`, without keeping the facts between its events.
    fn start(&self, graph: &NullGraph<'_>, needs: &Needs<'_>, block: &BasicBlock) -> Fact {
        let mut fact = self.out(graph, block);
        for event in graph.events_of(block.id).iter().rev() {
            apply(&mut fact, event, block.id, needs);
        }
        fact
    }

    fn walk(&mut self, graph: &NullGraph<'_>, needs: &Needs<'_>, block: &BasicBlock) -> Fact {
        let events = graph.events_of(block.id);
        let mut facts = vec![Fact::default(); events.len() + 1];
        facts[events.len()] = self.out(graph, block);
        for (index, event) in events.iter().enumerate().rev() {
            let mut fact = facts[index + 1].clone();
            apply(&mut fact, event, block.id, needs);
            facts[index] = fact;
        }
        let start = facts[0].clone();
        self.points.insert(block.id, facts);
        start
    }
}

/// Whether every normal path from each block ends in a `throw`, or goes round a loop for ever: the
/// blocks that no value can leave. It starts true everywhere and only turns false, so it settles.
fn throwing_blocks(graph: &NullGraph<'_>) -> Vec<bool> {
    let blocks = graph.graph.blocks();
    let mut throwing = vec![true; blocks.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for block in blocks.iter().rev() {
            let mut normal = block.successors.iter().filter(|edge| edge.kind != FlowEdgeKind::Exception).peekable();
            let now = graph.never.contains(&block.id)
                || if normal.peek().is_none() { ending(block).everything } else { normal.all(|edge| throwing[edge.target]) };
            if throwing[block.id] != now {
                throwing[block.id] = now;
                changed = true;
            }
        }
    }
    throwing
}

/// The variable that the null test ending `block` shows not to be null along an edge of `kind`.
fn non_null_on(graph: &NullGraph<'_>, block: usize, kind: FlowEdgeKind) -> Option<Span> {
    let test = graph.tests.get(&block)?;
    let holds = match kind {
        FlowEdgeKind::True => test.on_true,
        FlowEdgeKind::False => test.on_false,
        _ => None,
    }?;
    holds.is_non_null().then_some(test.variable)
}

/// What holds at the end of a block with no successor: nothing, or everything after a `throw`.
fn ending(block: &BasicBlock) -> Fact {
    let throwing = block
        .nodes
        .last()
        .is_some_and(|node| text(node).starts_with("throw"));
    if throwing {
        Fact::top()
    } else {
        Fact::default()
    }
}

/// Keeps the variables that both facts dereference, with the places of both.
fn meet(left: &Fact, right: &Fact) -> Fact {
    if left.everything {
        return right.clone();
    }
    if right.everything {
        return left.clone();
    }
    let sites = left
        .sites
        .iter()
        .filter_map(|(variable, sites)| {
            right.sites.get(variable).map(|others| {
                (
                    *variable,
                    sites.union(others).copied().collect::<BTreeSet<_>>(),
                )
            })
        })
        .collect();
    Fact {
        everything: false,
        sites,
    }
}

fn apply(fact: &mut Fact, event: &NullEvent<'_>, block: usize, needs: &Needs<'_>) {
    if fact.everything {
        return;
    }
    let sites = &mut fact.sites;
    match event.kind {
        Kind::Deref => {
            if let (Some(variable), Some(node)) = (event.variable, event.node) {
                sites.insert(variable, site(node.span, Use::Plain, block));
            }
        }
        Kind::Call => arguments(sites, event, block, needs),
        Kind::Return | Kind::Store => required(sites, event, block, needs),
        Kind::Write | Kind::Kill => {
            if let Some(variable) = event.variable {
                sites.remove(&variable);
            }
        }
        Kind::Compare | Kind::Equality => {}
    }
}

fn arguments(
    sites: &mut BTreeMap<Span, BTreeSet<Site>>,
    call: &NullEvent<'_>,
    block: usize,
    needs: &Needs<'_>,
) {
    for (index, arg) in call.args.iter().enumerate() {
        if let (Some(need), Some(variable)) = (needs.argument(call, index), arg.operand.variable) {
            sites.insert(variable, site(arg.node.span, need, block));
        }
    }
}

fn required(
    sites: &mut BTreeMap<Span, BTreeSet<Site>>,
    event: &NullEvent<'_>,
    block: usize,
    needs: &Needs<'_>,
) {
    let returned = event.kind == Kind::Return;
    let needed = if returned {
        needs.returns()
    } else {
        needs.field(&event.name)
    };
    if let (true, Some(variable), Some(node)) = (needed, event.operand.variable, event.node) {
        let need = if returned { Use::Return } else { Use::Field };
        sites.insert(variable, site(node.span, need, block));
    }
}

fn site(at: Span, need: Use, block: usize) -> BTreeSet<Site> {
    BTreeSet::from([Site { at, need, block }])
}
