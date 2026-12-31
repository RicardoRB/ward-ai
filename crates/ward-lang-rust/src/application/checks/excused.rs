//! The shape rules whose matches the rest of the file can excuse (#1414).
use crate::domain::excuses::{self, Excuse, excusing};
use crate::domain::lints;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody, forbidden_node};

fn excused(excuse: Excuse) -> CheckFactory {
    CheckFactory::with_modifiers(move |body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(excusing(Box::new(inner), excuse)))
    })
}

/// Like [`excused`], for a rule whose matches also say which Rust their advice needs.
fn excused_versioned(excuse: Excuse, need: lints::Need) -> CheckFactory {
    CheckFactory::with_modifiers(move |body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(excusing(lints::needing(Box::new(inner), need), excuse)))
    })
}

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    let excuses: [(&str, Excuse); 24] = [
        ("rust-as-ptr-cast-mut", excuses::as_ptr_cast_mut),
        ("rust-assign-op-pattern", excuses::assign_op_pattern),
        ("rust-explicit-iter-loop", excuses::explicit_iter_loop),
        ("rust-filter-map-bool-then", excuses::filter_map_bool_then),
        ("rust-explicit-outlives-requirements", excuses::explicit_outlives_requirements),
        ("rust-get-unwrap", excuses::get_unwrap),
        ("rust-insecure-random", excuses::insecure_random),
        ("rust-iter-count", excuses::iter_count),
        ("rust-macro-metavars-in-unsafe", excuses::macro_metavars_in_unsafe),
        ("rust-manual-bit-width", excuses::manual_bit_width),
        ("rust-manual-is-multiple-of", excuses::is_multiple_of),
        ("rust-needless-range-loop", excuses::needless_range_loop),
        ("rust-ok-expect", excuses::ok_expect),
        ("rust-redundant-as-str", excuses::redundant_as_str),
        ("rust-seek-to-start-instead-of-rewind", excuses::seek_to_start),
        ("rust-unnecessary-box-returns", excuses::unnecessary_box_returns),
        ("rust-unnecessary-semicolon", excuses::unnecessary_semicolon),
        ("rust-unused-async", excuses::unused_async),
        ("rust-unused-self", excuses::unused_self),
        ("rust-used-underscore-binding", excuses::used_underscore_binding),
        ("rust-used-underscore-items", excuses::used_underscore_items),
        ("rust-while-immutable-condition", excuses::while_immutable_condition),
        ("rust-while-let-on-iterator", excuses::while_let_on_iterator),
        ("rust-wrong-self-convention", excuses::wrong_self_convention),
    ];
    let versioned: [(&str, Excuse, lints::Need); 2] = [
        ("rust-assigning-clones", excuses::assigning_clones, lints::clone_into),
        ("rust-manual-inspect", excuses::manual_inspect, lints::inspect_of_value),
    ];
    excuses
        .into_iter()
        .map(|(name, excuse)| (name.to_owned(), excused(excuse)))
        .chain(versioned.into_iter().map(|(name, excuse, need)| (name.to_owned(), excused_versioned(excuse, need))))
        .collect()
}
