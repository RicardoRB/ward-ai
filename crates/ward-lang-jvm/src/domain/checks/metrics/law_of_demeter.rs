//! The law of Demeter as a distance: how many of the project's own objects a value is away from
//! the code that uses it. A value the method holds, makes or gets from itself is 1 away; reading a
//! getter or a field of an object whose type the project declares adds 1. A method call or a field
//! read on a value farther than `limit` reaches into the structure of a stranger, and it is
//! reported once, at the getter or field read that first goes over the limit. Only values of types
//! the project declares are reported, so a value of an unknown or a library's type says nothing.
//! [`demeter_distance`] computes the distances.
use crate::domain::checks::metrics::demeter_distance::{Distances, Step, reads_in};
use crate::domain::checks::unit_graphs;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const EXPRESSION: &str = "expression";

/// The check: the uses of values farther than `limit`.
pub struct LawOfDemeterCheck {
    message: String,
    limit: usize,
    /// The patterns that the whole qualified name of a receiver's type may match to be trusted.
    trusted: Vec<JavaRegex>,
}

impl LawOfDemeterCheck {
    /// A check with the message of the rule, the farthest distance it accepts and the types whose
    /// getters add no distance.
    #[must_use]
    pub const fn new(message: String, limit: usize, trusted: Vec<JavaRegex>) -> Self {
        Self { message, limit, trusted }
    }

    fn report(&self, found: BTreeMap<(usize, usize), Step>) -> Vec<RuleMatch> {
        found
            .into_values()
            .map(|step| RuleMatch::at(step.at, self.message.replace("{value}", &step.through)))
            .collect()
    }
}

impl RuleCheck for LawOfDemeterCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&[EXPRESSION], &[FactKind::Type, FactKind::Shape, FactKind::Call])
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.matches_typed_viewed(root, unit, types, &UnitViews::default())
    }

    fn matches_typed_viewed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts, views: &UnitViews) -> Vec<RuleMatch> {
        let expressions = visits(root, &|kind| kind == EXPRESSION);
        // A value is only farther than `limit` after that many reads, so a file without them
        // needs no graphs.
        if reads_in(&expressions, types) < self.limit {
            return Vec::new();
        }
        let graphs = unit_graphs::of(root, unit, views);
        let distances = Distances::new(root, types, &graphs, &self.trusted, self.limit);
        let mut found = BTreeMap::new();
        let uses = expressions.iter().filter_map(|visit| used_value(visit.node));
        for value in uses.filter(|value| types.reach_of(&value.span).is_some()) {
            if let Some(step) = distances.over(value) {
                found.insert((step.at.start_offset(), step.at.end_offset()), step);
            }
        }
        self.report(found)
    }
}

/// The value that `expression` calls a method on or reads a field of, unless it is the object's own
/// `this` or `super`.
fn used_value(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let [value, dot, member] = expression.children.as_slice() else { return None };
    (value.kind == EXPRESSION && dot.kind == "'.'" && matches!(member.kind.as_str(), "methodCall" | "identifier"))
        .then_some(value)
}
