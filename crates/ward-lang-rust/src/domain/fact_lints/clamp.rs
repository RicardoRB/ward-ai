//! `manual-clamp` (#1327): `value.max(low).min(high)` or `value.min(high).max(low)` where both bounds are known and
//! `low <= high`, so `clamp` is the same value and does not panic. A bound is a literal, or what the compiler's facts
//! say an argument is worth: constant arithmetic and the `const` and immutable `static` items of the project.
use super::receivers::{Bound, bounds_in_order, literal_bound};
use super::shapes::{every, method_call};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{ConstantValue, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// What a float `clamp` does differently: `max` and `min` give a bound for a `NaN` value.
const NAN_NOTE: &str = ", which keeps a NaN value where max and min give a bound";

struct Clamp {
    inner: Box<dyn RuleCheck>,
}

/// The shape check `inner`, with the matches whose bounds are known and in order.
#[must_use]
pub fn known_clamp(inner: Box<dyn RuleCheck>) -> Box<dyn RuleCheck> {
    Box::new(Clamp { inner })
}

impl Clamp {
    fn kept(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.inner.matches(root, unit).into_iter().filter_map(|found| confirmed(root, found, types)).collect()
    }
}

impl RuleCheck for Clamp {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&["expression"], &[FactKind::Constant])
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.kept(root, unit, &UnitTypeFacts::default())
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.kept(root, unit, types)
    }
}

/// The finding at `found` when its bounds are known and in order; with float bounds the message
/// says what `clamp` does with a `NaN`.
fn confirmed(root: &SyntaxNode, found: RuleMatch, types: &UnitTypeFacts) -> Option<RuleMatch> {
    let span = found.span?;
    let known = |bound: &SyntaxNode| literal_bound(bound).or_else(|| constant_bound(types, bound));
    let at = every(root, "expression").into_iter().filter(|e| e.span == span);
    let pair = at.into_iter().filter_map(bounds).find(|pair| ordered(*pair, &known))?;
    let message = match known(pair.0) {
        Some(Bound::Float(_)) => format!("{}{NAN_NOTE}", found.message),
        _ => found.message,
    };
    Some(RuleMatch { message, certainty: Certainty::High, ..found })
}

/// The lower and upper bound of `value.max(low).min(high)` or `value.min(high).max(low)`.
pub(super) fn bounds(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    let bounding = |node| method_call(node).filter(|m| matches!(m.name.as_str(), "min" | "max") && m.arguments.len() == 1);
    let outer = bounding(node)?;
    let inner = bounding(outer.receiver).filter(|m| m.name != outer.name)?;
    Some(if outer.name == "min" { (inner.arguments[0], outer.arguments[0]) } else { (outer.arguments[0], inner.arguments[0]) })
}

/// Whether `resolve` knows both bounds and the lower is no greater than the upper.
pub(super) fn ordered((low, high): (&SyntaxNode, &SyntaxNode), resolve: &dyn Fn(&SyntaxNode) -> Option<Bound>) -> bool {
    resolve(low).zip(resolve(high)).is_some_and(|(low, high)| bounds_in_order(low, high))
}

/// The number the compiler's facts say `argument` is worth.
fn constant_bound(types: &UnitTypeFacts, argument: &SyntaxNode) -> Option<Bound> {
    match types.at(&argument.span).constant {
        Some(ConstantValue::Long(amount)) => Some(Bound::Integer(amount.into())),
        Some(ConstantValue::Double(amount)) => Some(Bound::Float(amount)),
        _ => None,
    }
}
