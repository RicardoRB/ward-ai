//! Finds a null that is certain to be dereferenced later although no single dereference sees it
//! as null: a point where a variable holds null, the assignment or the branch of a null test, from
//! which every path dereferences the variable before writing it again, as far as the paths that do
//! not end in an exception go. Each such variable is reported once, at the first of its places.

use super::backward::{Fact, Site, Use};
use super::events::{Kind, NullEvent, Operand};
use super::solved::NullSolved;
use super::states::{self, Nullity, State};
use super::window::{earlier, last};
use super::{Finding, Pattern};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{FlowEdgeKind, Span, SyntaxNode};

/// The findings of `body`.
pub(super) fn of(body: &NullSolved<'_>) -> Vec<Finding> {
    let mut doomed = Doomed {
        body,
        notes: BTreeMap::new(),
        at_site: BTreeMap::new(),
        origin: BTreeMap::new(),
    };
    doomed.collect();
    doomed.report()
}

struct Doomed<'b, 'a> {
    body: &'b NullSolved<'a>,
    notes: BTreeMap<Span, BTreeSet<Site>>,
    at_site: BTreeMap<Span, Option<Nullity>>,
    origin: BTreeMap<Span, Span>,
}

impl Doomed<'_, '_> {
    fn collect(&mut self) {
        let body = self.body;
        for (id, entry) in &body.thrown {
            let mut state = body.normal.get(id).unwrap_or(entry).clone();
            let events = body.graph.events_of(*id);
            for (index, event) in events.iter().enumerate() {
                self.note(&state, &body.backward.before(*id, index), event.node);
                self.remember(event, &state);
                states::apply(&mut state, event);
            }
            self.note(
                &state,
                &body.backward.before(*id, events.len()),
                last(events),
            );
            self.edges(*id, &state);
        }
    }

    /// Notes the variables that hold null on an edge and are dereferenced on every path after it.
    fn edges(&mut self, id: usize, state: &State) {
        let body = self.body;
        let Some(block) = body.graph.graph.blocks().get(id) else {
            return;
        };
        if body.graph.never.contains(&id) {
            return;
        }
        let test = body.graph.tests.get(&id);
        let at = last(body.graph.events_of(id));
        for edge in &block.successors {
            if edge.kind != FlowEdgeKind::Exception {
                let sent = states::refined(state, test, edge.kind);
                self.note(&sent, &body.backward.in_fact(edge.target), at);
            }
        }
    }

    /// Notes the null variables that the dereferences after `at` need.
    fn note(&mut self, state: &State, fact: &Fact, at: Option<&SyntaxNode>) {
        if fact.everything {
            return;
        }
        for (variable, nullity) in state {
            let Some(sites) = fact
                .sites
                .get(variable)
                .filter(|_| *nullity == Nullity::Null)
            else {
                continue;
            };
            self.notes.entry(*variable).or_default().extend(sites);
            if let Some(at) = at {
                let source = self
                    .origin
                    .get(variable)
                    .map_or(at.span, |known| earlier(*known, at.span));
                self.origin.insert(*variable, source);
            }
        }
    }

    /// Notes what the variables an event dereferences, passes, returns or stores held before it.
    fn remember(&mut self, event: &NullEvent<'_>, state: &State) {
        if event.kind == Kind::Deref
            && let (Some(node), Some(variable)) = (event.node, event.variable)
        {
            self.at_site
                .insert(node.span, state.get(&variable).copied());
        }
        for arg in &event.args {
            self.keep(arg.node.span, &arg.operand, state);
        }
        if let Some(node) = event.node {
            self.keep(node.span, &event.operand, state);
        }
    }

    fn keep(&mut self, at: Span, operand: &Operand, state: &State) {
        if let Some(variable) = operand.variable {
            self.at_site.insert(at, state.get(&variable).copied());
        }
    }

    fn report(&self) -> Vec<Finding> {
        self.notes
            .iter()
            .filter(|(_, sites)| {
                sites.iter().any(|site| {
                    self.at_site.get(&site.at).copied().flatten() != Some(Nullity::Null)
                })
            })
            .filter_map(|(variable, sites)| self.finding(sites, self.origin.get(variable).copied()))
            .collect()
    }

    fn finding(&self, sites: &BTreeSet<Site>, source: Option<Span>) -> Option<Finding> {
        let first = sites.iter().min_by_key(|site| site.at.start_offset())?;
        let exceptional = sites
            .iter()
            .all(|site| !self.body.normal.contains_key(&site.block));
        Some(Finding {
            pattern: pattern(sites.len(), first.need, exceptional),
            at: first.at,
            sources: source.into_iter().collect(),
        })
    }
}

fn pattern(sites: usize, first: Use, exceptional: bool) -> Pattern {
    if sites > 1 {
        return if exceptional {
            Pattern::GuaranteedDerefOnExceptionPath
        } else {
            Pattern::GuaranteedDeref
        };
    }
    match first {
        Use::Parameter => Pattern::NullParamDeref,
        Use::Return => Pattern::NonnullReturnViolation,
        Use::Field => Pattern::StoreIntoNonnullField,
        Use::Plain if exceptional => Pattern::NullOnSomePathException,
        Use::Plain => Pattern::NullOnSomePath,
    }
}
