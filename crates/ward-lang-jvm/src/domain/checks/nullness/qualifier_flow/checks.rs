//! The checks of one type qualifier on a body: where a value that promises one thing meets a
//! requirement for another, and which sources cannot satisfy what is required of them. The
//! findings are collected without duplicates, each at the place that requires the qualifier.

use super::Pattern;
use super::sites::QualSites;
use super::state::{Helds, Need, Needs, Origin, Sink, Source};
use super::when::{Flow, When};
use crate::domain::checks::nullness::null_flow::events::{Kind, NullEvent, Operand};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode, VariableAccess};

/// One finding: what was found, and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Found {
    pub pattern: Pattern,
    pub at: Span,
}

/// The findings of one qualifier on one body.
pub(super) struct QualChecks<'g, 's> {
    sites: &'g QualSites<'s>,
    found: BTreeSet<Found>,
}

impl<'g, 's> QualChecks<'g, 's> {
    /// Checks over the sources and sinks of `sites`.
    pub(super) const fn new(sites: &'g QualSites<'s>) -> Self {
        Self {
            sites,
            found: BTreeSet::new(),
        }
    }

    /// What was found.
    pub(super) fn found(self) -> Vec<Found> {
        self.found.into_iter().collect()
    }

    /// Reports the variables that promise one thing here and are required to be another later.
    pub(super) fn conflicts(&mut self, state: &Helds, needs: &Needs) {
        let strict = self.sites.qualifier.strict;
        for (variable, need) in needs {
            if let Some(held) = state.get(variable)
                && Flow::conflict(strict, held.flow, need.flow)
            {
                self.add_at_first(pattern(strict, held.flow, need.flow), need);
            }
        }
    }

    /// Adds a finding.
    pub(super) fn add(&mut self, pattern: Pattern, at: Span) {
        self.found.insert(Found { pattern, at });
    }

    /// Adds a finding at the first place that `need` comes from.
    fn add_at_first(&mut self, pattern: Pattern, need: &Need) {
        if let Some(at) = first(need) {
            self.add(pattern, at);
        }
    }

    /// Looks at a value that a call or field gives straight to a place that requires a qualifier.
    pub(super) fn sink(
        &mut self,
        operand: &Operand,
        node: Option<&SyntaxNode>,
        at: Span,
        when: Option<When>,
    ) {
        let Some(when) = when.filter(|when| Flow::of(*when) != Flow::Unknown) else {
            return;
        };
        if let Some(source) = self.tracked_source(operand, node) {
            let need = Need {
                flow: Flow::of(when),
                sinks: BTreeSet::from([Sink { at, when }]),
            };
            self.source(source, &need);
        }
    }

    /// Looks at the value a write gives a variable when it comes from a call or field.
    pub(super) fn written(&mut self, event: &NullEvent<'_>, after: &Needs) {
        if event.kind != Kind::Write {
            return;
        }
        let need = event.variable.and_then(|variable| after.get(&variable));
        if let (Some(source), Some(need)) = (self.tracked_source(&event.operand, event.node), need)
        {
            self.source(source, need);
        }
    }

    fn tracked_source(&self, operand: &Operand, node: Option<&SyntaxNode>) -> Option<Source> {
        self.sites
            .source_of(operand, node)
            .filter(|source| self.sites.tracked(source))
    }

    /// Reports a source whose value is later required to be what the source cannot promise.
    fn source(&mut self, source: Source, need: &Need) {
        let strict = self.sites.qualifier.strict;
        let promised = Flow::of(source.when);
        let never = need.flow == Flow::Never;
        let found = if Flow::conflict(strict, promised, need.flow) {
            Some(pattern(strict, promised, need.flow))
        } else if Flow::source_conflicts(strict, need.flow, source.when) {
            Some(if never {
                Pattern::MaybeSourceValueReachesNeverSink
            } else {
                Pattern::MaybeSourceValueReachesAlwaysSink
            })
        } else if explicit_unknown_parameter(source) {
            Some(if never {
                Pattern::ExplicitUnknownSourceValueReachesNeverSink
            } else {
                Pattern::ExplicitUnknownSourceValueReachesAlwaysSink
            })
        } else {
            None
        };
        if let Some(found) = found {
            self.add_at_first(found, need);
        }
    }

    /// Looks at the parameters of the body as sources, given what is required of them.
    pub(super) fn parameters(
        &mut self,
        parameters: &[&VariableAccess],
        initial: &Helds,
        needs: &Needs,
    ) {
        for parameter in parameters {
            if let (Some(held), Some(need)) = (
                initial.get(&parameter.declaration),
                needs.get(&parameter.declaration),
            ) {
                for source in &held.sources {
                    self.source(*source, need);
                }
            }
        }
    }
}

fn explicit_unknown_parameter(source: Source) -> bool {
    source.when == When::Unknown && source.origin == Origin::Parameter && source.explicit
}

fn pattern(strict: bool, flow: Flow, needed: Flow) -> Pattern {
    if strict && flow == Flow::Unknown {
        Pattern::UnknownValueUsedWhereAlwaysStrictlyRequired
    } else if needed == Flow::Never {
        Pattern::AlwaysValueUsedWhereNeverRequired
    } else {
        Pattern::NeverValueUsedWhereAlwaysRequired
    }
}

/// The first place, in the source, that the requirement comes from.
fn first(need: &Need) -> Option<Span> {
    need.sinks
        .iter()
        .map(|sink| sink.at)
        .min_by_key(Span::start_offset)
}
