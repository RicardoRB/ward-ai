//! The checks that read the type facts of Rust files (#681): each reports a place only where the
//! facts say what its decision rests on, and nothing where a type or a target is unknown.
mod batch14;
mod blocks_and_numbers;
mod clamp;
mod expression_types;
mod expressions;
mod gate;
mod format;
mod indexing;
mod peekable;
mod receivers;
mod refined;
mod resolution;
mod shapes;
mod slicing;
mod typed;
mod uninhabited;
mod usage;
mod zombie;

pub use peekable::only_iterated;
pub use receivers::{BOOL_ASSERT, CLAMP_BOUNDS, GET_THEN_CHECK, INSTANT_ELAPSED, IO_AMOUNT, PEEKABLE_BINDING};
pub use refined::{Refine, Verdict, refined};
pub use batch14::{needless_pass_by_ref_mut, needless_pass_by_value, transmute_undefined_repr};
pub use expression_types::{
    cast_enum_truncation, cast_lossless, cast_ptr_alignment, cast_slice_different_sizes, cloned_instead_of_copied, drop_non_drop,
    explicit_auto_deref, flat_map_option, forget_non_drop, ignored_unit_patterns, implicit_clone, inefficient_to_string, large_enum_variant,
    large_types_passed_by_value, match_wildcard_for_single_variants, missing_trait_methods,
};
pub use expressions::{
    mut_mutex_lock, needless_borrow, needless_nonzero_get, needless_option_as_deref, pattern_type_mismatch, ref_binding_to_reference,
    renamed_function_params, result_large_err, stable_sort_primitive, suspicious_to_owned, type_id_on_box, unnecessary_debug_formatting,
    unnecessary_fallible_conversions, unnecessary_to_owned, useless_asref, zst_offset,
};
pub use resolution::{
    cast_enum_constructor, invalid_regex, rest_pat_in_fully_bound_structs, rest_pattern_accessible_field, serde_api_misuse,
    unused_async_trait_impl,
};
pub use blocks_and_numbers::{index_refutable_slice, multiple_unsafe_ops_per_block, non_zero_suggestions, pointers_in_nomem_asm_block};
pub use format::uninlined_format_args;
pub use gate::{boxed_local, chunks_exact_to_as_chunks, inherent_to_string_shadow_display, iter_with_drain, needless_borrows_for_generic_args};
pub use clamp::known_clamp;
pub use slicing::redundant_slicing;
pub use indexing::missing_asserts_for_indexing;
pub use zombie::{DROPPING_STRUCT, PLAIN_STRUCT, zombie_processes};
pub use uninhabited::uninhabited_references;
pub use typed::{
    assert_is_empty, by_ref_peekable_peek, coerce_container_to_any, invalid_upcast_comparisons, iter_out_of_bounds,
    let_underscore_future, let_underscore_must_use, mismatched_bit_width_type, significant_drop_tightening, unit_arg,
    unnecessary_mut_passed, volatile_composites,
};
pub use usage::{
    collection_is_never_read, needless_type_cast, readonly_write_lock, redundant_clone, redundant_iter_cloned, unused_trait_names,
};

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, Resolved, UnitTypeFacts};
use std::collections::BTreeSet;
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

/// A check that reports every node of `kinds` that the compiler's resolution marks with `fact`
/// (#1248). Where the facts are missing it reports nothing.
struct ResolvedCheck {
    message: String,
    need: FactNeed,
    fact: Resolved,
}

impl RuleCheck for ResolvedCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        self.need.clone()
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        collect_resolved(root, &self.need.node_kinds, types, self.fact, &mut found);
        found.into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

fn collect_resolved(node: &SyntaxNode, kinds: &BTreeSet<String>, types: &UnitTypeFacts, fact: Resolved, found: &mut Vec<Span>) {
    if kinds.contains(node.kind.as_str()) && types.at(&node.span).more.resolved.contains(&fact) {
        found.push(node.span);
    }
    node.children.iter().for_each(|child| collect_resolved(child, kinds, types, fact, found));
}

fn resolved(message: String, kinds: &[&str], fact: Resolved) -> Box<dyn RuleCheck> {
    Box::new(ResolvedCheck { message, need: FactNeed::of(kinds, &[FactKind::Resolution]), fact })
}

/// An import that nothing in its module or the modules below uses, by the compiler's own names.
#[must_use]
pub fn unused_imports(message: String) -> Box<dyn RuleCheck> {
    resolved(message, &["useTree"], Resolved::UnusedImport)
}

/// A private or crate-private item that nothing in the crate names.
#[must_use]
pub fn dead_code(message: String) -> Box<dyn RuleCheck> {
    resolved(message, &["identifier"], Resolved::UnusedItem)
}

/// A `.clone()` whose receiver is a `Copy` type.
#[must_use]
pub fn clone_on_copy(message: String) -> Box<dyn RuleCheck> {
    resolved(message, &["expression"], Resolved::CloneOnCopy)
}
