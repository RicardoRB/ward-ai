//! Reports one SpotBugs `TQ` type qualifier pattern from a data-flow over the control-flow graph
//! of each body, the way SpotBugs' `CheckTypeQualifiers` does: what flows forward from the
//! parameters, calls and fields that carry a qualifier meets what the code later requires of it,
//! and the two must not conflict. Only type qualifiers declared in the file, and methods and
//! fields of the file, take part; a value whose qualifier is not known is never reported. The
//! rules of all patterns share one analysis of the file.

mod backward;
mod checks;
mod forward;
mod report;
mod scope;
mod sites;
mod state;
mod when;

use crate::domain::checks::nullness::null_flow::events;
use crate::domain::checks::nullness::null_flow::solved;
use crate::domain::checks::unit_graphs;
use crate::domain::checks::unit_pattern::{UnitPattern, UnitPatternCheck};
use backward::QualBackward;
use checks::Found;
use forward::QualForward;
use report::QualReport;
use scope::{Method, Qualifier, QualifierScope};
use sites::QualSites;
use state::{Held, Helds, Origin};
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit, Span, SyntaxNode, VariableAccess};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::UnitViews;
use ward_analysis_engine::domain::rule::FactNeed;

/// The patterns the check can report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pattern {
    /// A value that always has the qualifier reaches a place that requires it never.
    AlwaysValueUsedWhereNeverRequired,
    /// A value that never has the qualifier reaches a place that requires it always.
    NeverValueUsedWhereAlwaysRequired,
    /// An unknown value reaches a place that strictly requires the qualifier.
    UnknownValueUsedWhereAlwaysStrictlyRequired,
    /// Two values with conflicting qualifiers are compared.
    ComparingValuesWithIncompatibleTypeQualifiers,
    /// A value that may have the qualifier reaches a place that requires it always.
    MaybeSourceValueReachesAlwaysSink,
    /// A value that may have the qualifier reaches a place that requires it never.
    MaybeSourceValueReachesNeverSink,
    /// A parameter explicitly marked unknown reaches a place that requires it always.
    ExplicitUnknownSourceValueReachesAlwaysSink,
    /// A parameter explicitly marked unknown reaches a place that requires it never.
    ExplicitUnknownSourceValueReachesNeverSink,
}

const PATTERNS: [(&str, Pattern); 8] = [
    (
        "always_value_used_where_never_required",
        Pattern::AlwaysValueUsedWhereNeverRequired,
    ),
    (
        "never_value_used_where_always_required",
        Pattern::NeverValueUsedWhereAlwaysRequired,
    ),
    (
        "unknown_value_used_where_always_strictly_required",
        Pattern::UnknownValueUsedWhereAlwaysStrictlyRequired,
    ),
    (
        "comparing_values_with_incompatible_type_qualifiers",
        Pattern::ComparingValuesWithIncompatibleTypeQualifiers,
    ),
    (
        "maybe_source_value_reaches_always_sink",
        Pattern::MaybeSourceValueReachesAlwaysSink,
    ),
    (
        "maybe_source_value_reaches_never_sink",
        Pattern::MaybeSourceValueReachesNeverSink,
    ),
    (
        "explicit_unknown_source_value_reaches_always_sink",
        Pattern::ExplicitUnknownSourceValueReachesAlwaysSink,
    ),
    (
        "explicit_unknown_source_value_reaches_never_sink",
        Pattern::ExplicitUnknownSourceValueReachesNeverSink,
    ),
];

impl Pattern {
    /// The pattern a rule's `mode` names, read like the Java enum: case and `-` or `_` ignored.
    #[must_use]
    pub fn named(mode: &str) -> Option<Self> {
        let wanted = mode.replace('-', "_").to_lowercase();
        PATTERNS
            .iter()
            .find(|(name, _)| *name == wanted)
            .map(|(_, pattern)| *pattern)
    }
}

/// The check: the findings of one pattern.
pub type TypeQualifierCheck = UnitPatternCheck<Pattern>;

impl UnitPattern for Pattern {
    fn needs() -> FactNeed {
        FactNeed::of(&["expression"], &[FactKind::Call])
    }

    fn found_in(root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts, views: &UnitViews) -> Vec<(Self, Span)> {
        let found = analyse(root, unit, types, views);
        found.into_iter().map(|found| (found.pattern, found.at)).collect()
    }
}

/// The findings of `root`, the tree of `unit`.
fn analyse(root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts, views: &UnitViews) -> Vec<Found> {
    let scope = QualifierScope::of(root);
    if scope.qualifiers.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for graph in &*unit_graphs::of(root, unit, views) {
        for qualifier in scope.qualifiers.values() {
            found.extend(body(graph, &scope, qualifier, types));
        }
    }
    found
}

fn body(
    graph: &ControlFlowGraph,
    scope: &QualifierScope,
    qualifier: &Qualifier,
    types: &UnitTypeFacts,
) -> Vec<Found> {
    let name = graph.body();
    let hash = name.find('#');
    let owner = hash.map_or("", |hash| &name[..hash]);
    // A graph names a type of a package `package:Type`.
    let type_name = owner.rsplit(['.', '$', ':']).next().unwrap_or_default();
    let method = hash.and_then(|hash| scope.methods.get(&format!("{type_name}{}", &name[hash..])));
    let sites = QualSites {
        types,
        scope,
        qualifier,
        type_name: type_name.to_owned(),
        method,
    };
    let events: Vec<_> = graph.blocks().iter().map(events::of).collect();
    let forward = QualForward::new(graph, &events, &sites);
    let backward = QualBackward::solve(graph, &events, &sites);
    let parameters = solved::parameters(graph);
    let initial = initial(&parameters, method, qualifier);
    QualReport::new(graph, &sites, forward, backward).run(&parameters, &initial)
}

/// What each parameter holds at the start: what its declaration says, or unknown.
fn initial(
    parameters: &[&VariableAccess],
    method: Option<&Method>,
    qualifier: &Qualifier,
) -> Helds {
    parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| {
            let declared = method
                .and_then(|method| method.parameters.get(index))
                .and_then(|applied| applied.get(&qualifier.name))
                .copied();
            let source = sites::source(Origin::Parameter, declared);
            (parameter.declaration, Held::of(source))
        })
        .collect()
}
