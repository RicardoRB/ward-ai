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

/// A check that reports every node of `kinds` that the facts of the compiler mark with `tag`
/// (#1248): an import nothing uses, a private item nothing uses, a `clone` on a `Copy` type.
struct MarkedCheck {
    message: String,
    need: FactNeed,
    tag: &'static str,
}

impl RuleCheck for MarkedCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        self.need.clone()
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        collect_marked(root, &self.need.node_kinds, types, self.tag, &mut found);
        found.into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

fn collect_marked(node: &SyntaxNode, kinds: &std::collections::BTreeSet<String>, types: &UnitTypeFacts, tag: &str, found: &mut Vec<Span>) {
    if kinds.contains(&node.kind) && types.at(&node.span).annotations.iter().any(|a| a == tag) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| collect_marked(c, kinds, types, tag, found));
}

fn marked(message: String, kinds: &[&str], tag: &'static str) -> Box<dyn RuleCheck> {
    Box::new(MarkedCheck { message, need: FactNeed::of(kinds, &[FactKind::Annotations]), tag })
}

/// An import that nothing in its module or the modules below uses, by the compiler's own names.
#[must_use]
pub fn resolved_unused_imports(message: String) -> Box<dyn RuleCheck> {
    marked(message, &["useTree"], "unused-import")
}

/// A private or crate-private item that nothing in the crate names.
#[must_use]
pub fn resolved_dead_code(message: String) -> Box<dyn RuleCheck> {
    marked(message, &["identifier"], "dead-code")
}

/// A `.clone()` whose receiver is a `Copy` type.
#[must_use]
pub fn resolved_clone_on_copy(message: String) -> Box<dyn RuleCheck> {
    marked(message, &["expression"], "clone-on-copy")
}
