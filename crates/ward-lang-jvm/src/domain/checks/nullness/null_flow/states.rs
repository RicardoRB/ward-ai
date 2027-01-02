//! The forward half of the null data-flow: for each local variable of a body, whether it holds
//! null, a value that is not null, or a value that the code already dereferenced, when every path
//! to a point agrees. A variable without an entry is unknown, and nothing is reported about it.

use super::events::{Kind, NullEvent, Operand, Test};
use super::solved::NullGraph;
use std::collections::{BTreeMap, VecDeque};
use ward_analysis_api::domain::ir::{FlowEdge, FlowEdgeKind, Span};

/// What the data-flow knows about a local variable at a point; a variable it lacks is unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Nullity {
    /// The variable holds null on every path that reaches the point.
    Null,
    /// The variable holds a value that is not null on every path, from a literal or a check.
    NonNull,
    /// The variable holds a value that is not null because the code already dereferenced it.
    Derefed,
    /// The variable is a parameter that its annotation says may be null, and nothing checked it.
    Parameter,
}

impl Nullity {
    /// Whether the value is known not to be null.
    pub(super) const fn is_non_null(self) -> bool {
        matches!(self, Self::NonNull | Self::Derefed)
    }
}

/// The nullity of each known variable, by its declaration.
pub(super) type State = BTreeMap<Span, Nullity>;

/// Keeps what both states agree on; two values that are not null meet as not null.
pub(super) fn meet(left: &State, right: &State) -> State {
    left.iter()
        .filter_map(|(variable, value)| {
            agree(*value, right.get(variable).copied()).map(|met| (*variable, met))
        })
        .collect()
}

fn agree(left: Nullity, right: Option<Nullity>) -> Option<Nullity> {
    let right = right?;
    if left == right {
        Some(left)
    } else if left.is_non_null() && right.is_non_null() {
        Some(Nullity::NonNull)
    } else {
        None
    }
}

/// Applies `event` to `state`.
pub(super) fn apply(state: &mut State, event: &NullEvent<'_>) {
    let Some(variable) = event.variable else {
        return;
    };
    match event.kind {
        Kind::Write => match value_of(state, &event.operand) {
            Some(value) => {
                state.insert(variable, value);
            }
            None => {
                state.remove(&variable);
            }
        },
        Kind::Kill => {
            state.remove(&variable);
        }
        Kind::Deref => {
            state.insert(variable, Nullity::Derefed);
        }
        _ => {}
    }
}

fn value_of(state: &State, operand: &Operand) -> Option<Nullity> {
    if operand.is_null {
        return Some(Nullity::Null);
    }
    if operand.non_null {
        return Some(Nullity::NonNull);
    }
    operand
        .variable
        .and_then(|variable| state.get(&variable).copied())
}

/// The state on the branch of kind `kind` after the test that ends the block.
pub(super) fn refined(state: &State, test: Option<&Test>, kind: FlowEdgeKind) -> State {
    let holds = test.and_then(|test| match kind {
        FlowEdgeKind::True => test.on_true.map(|holds| (test.variable, holds)),
        FlowEdgeKind::False => test.on_false.map(|holds| (test.variable, holds)),
        _ => None,
    });
    let Some((variable, holds)) = holds else {
        return state.clone();
    };
    let known_non_null = state.get(&variable).is_some_and(|now| now.is_non_null());
    let mut sent = state.clone();
    if holds != Nullity::Null || !known_non_null {
        sent.insert(variable, holds);
    }
    sent
}

/// The state at the start of every block the analysis reaches. With `exceptional` the analysis
/// also follows the edges that leave a block when a statement throws.
pub(super) fn entries(
    graph: &NullGraph<'_>,
    exceptional: bool,
    initial: &State,
) -> BTreeMap<usize, State> {
    let blocks = graph.graph.blocks();
    let mut entry = BTreeMap::from([(graph.graph.entry(), initial.clone())]);
    let mut pending = VecDeque::from([graph.graph.entry()]);
    while let Some(id) = pending.pop_front() {
        let Some(block) = blocks.get(id) else {
            continue;
        };
        let mut before = Vec::new();
        let mut state = entry.get(&id).cloned().unwrap_or_default();
        for event in graph.events_of(id) {
            if matches!(event.kind, Kind::Call | Kind::Deref) {
                before.push(state.clone());
            }
            apply(&mut state, event);
        }
        for edge in &block.successors {
            if let Some(sent) = along(graph, exceptional, id, edge, &state, &before)
                && merge(&mut entry, edge.target, sent)
            {
                pending.push_back(edge.target);
            }
        }
    }
    entry
}

fn along(
    graph: &NullGraph<'_>,
    exceptional: bool,
    block: usize,
    edge: &FlowEdge,
    state: &State,
    before: &[State],
) -> Option<State> {
    if edge.kind == FlowEdgeKind::Exception {
        return exceptional.then(|| thrown(state, before));
    }
    if graph.never.contains(&block) {
        return None;
    }
    Some(refined(state, graph.tests.get(&block), edge.kind))
}

/// The state when the block throws: what holds before every call and dereference, or at the end
/// of a block that has none, where the edge only enters a handler.
fn thrown(state: &State, before: &[State]) -> State {
    let mut met = before.first().unwrap_or(state).clone();
    for each in before {
        met = meet(&met, each);
    }
    met
}

fn merge(entry: &mut BTreeMap<usize, State>, target: usize, sent: State) -> bool {
    let merged = match entry.get(&target) {
        None => sent,
        Some(known) => meet(known, &sent),
    };
    let changed = entry.get(&target) != Some(&merged);
    if changed {
        entry.insert(target, merged);
    }
    changed
}
