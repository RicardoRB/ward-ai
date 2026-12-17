//! The checks that read the type facts of Rust files (#681): each reports a place only where the
//! facts say what its decision rests on, and nothing where a type or a target is unknown.
mod resolution;
mod shapes;
mod typed;

pub use resolution::{
    cast_enum_constructor, invalid_regex, rest_pat_in_fully_bound_structs, rest_pattern_accessible_field, serde_api_misuse,
    unused_async_trait_impl,
};
pub use typed::{
    assert_is_empty, by_ref_peekable_peek, coerce_container_to_any, invalid_upcast_comparisons, iter_out_of_bounds,
    let_underscore_future, let_underscore_must_use, mismatched_bit_width_type, significant_drop_tightening, unit_arg,
    unnecessary_mut_passed, volatile_composites,
};

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// Finds the places of one check in a tree, given the facts of its unit.
type Find = fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span>;

/// A check that reports its message at each place its finder returns. Without facts it reports
/// nothing, because only [`RuleCheck::matches_typed`] runs it.
struct FactCheck {
    message: String,
    need: FactNeed,
    find: Find,
}

impl FactCheck {
    fn boxed(message: String, kinds: &[&str], find: Find) -> Box<dyn RuleCheck> {
        Box::new(Self { message, need: FactNeed::of(kinds, &[FactKind::Type, FactKind::Call, FactKind::Members]), find })
    }
}

impl RuleCheck for FactCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        self.need.clone()
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut spans = (self.find)(root, types);
        spans.sort_by_key(|span| (span.start_line(), span.start_column()));
        spans.dedup();
        spans.into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

/// The kinds whose spans most checks ask the facts about.
const EXPRESSIONS: [&str; 3] = ["expression", "pathExpression", "literalExpression"];
