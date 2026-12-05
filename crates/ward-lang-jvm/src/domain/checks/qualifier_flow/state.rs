//! The values of the forward and backward flow of one type qualifier, and their joins.

use super::when::{Flow, When};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::Span;

/// Where a value gets its qualifier from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Origin {
    /// A parameter of the method.
    Parameter,
    /// The value a called method returns.
    ReturnValue,
    /// The value of a field.
    FieldLoad,
}

/// A source of a value: what kind, what the declaration says, and whether it says it with an
/// annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Source {
    pub origin: Origin,
    pub when: When,
    pub explicit: bool,
}

/// A value that flows forward: what is known and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Held {
    pub flow: Flow,
    pub sources: BTreeSet<Source>,
}

impl Held {
    /// The value of one source.
    pub(super) fn of(source: Source) -> Self {
        Self {
            flow: Flow::of(source.when),
            sources: BTreeSet::from([source]),
        }
    }
}

/// A place that requires a qualifier, and what it requires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Sink {
    pub at: Span,
    pub when: When,
}

/// A requirement that flows backward: what is required and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Need {
    pub flow: Flow,
    pub sinks: BTreeSet<Sink>,
}

/// The forward state: what each variable holds, by declaration.
pub(super) type Helds = BTreeMap<Span, Held>;

/// The backward state: what is required of each variable, by declaration.
pub(super) type Needs = BTreeMap<Span, Need>;

/// Joins two forward states; a variable only one of them knows keeps its value.
pub(super) fn meet_held(left: &Helds, right: &Helds) -> Helds {
    let mut met = left.clone();
    for (variable, held) in right {
        merge(&mut met, *variable, held.clone(), join_held);
    }
    met
}

fn join_held(left: Held, right: Held) -> Held {
    Held {
        flow: left.flow.meet(right.flow),
        sources: left.sources.union(&right.sources).copied().collect(),
    }
}

/// Joins two backward states; a variable only one of them knows keeps its requirement.
pub(super) fn meet_need(left: &Needs, right: &Needs) -> Needs {
    let mut met = left.clone();
    for (variable, need) in right {
        merge(&mut met, *variable, need.clone(), join_need);
    }
    met
}

/// Joins two requirements of one variable.
pub(super) fn join_need(left: Need, right: Need) -> Need {
    Need {
        flow: left.flow.meet(right.flow),
        sinks: left.sinks.union(&right.sinks).copied().collect(),
    }
}

/// Puts `value` for `key`, joined with the value already there.
pub(super) fn merge<T>(map: &mut BTreeMap<Span, T>, key: Span, value: T, join: fn(T, T) -> T) {
    let joined = match map.remove(&key) {
        Some(known) => join(known, value),
        None => value,
    };
    map.insert(key, joined);
}
