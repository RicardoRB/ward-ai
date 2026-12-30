//! The shape rules whose matches the rest of the file can excuse (#1414).
use crate::domain::excuses::{self, Excuse, excusing, excusing_typed};
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody, forbidden_node};

fn excused(excuse: Excuse) -> CheckFactory {
    CheckFactory::with_modifiers(move |body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(excusing(Box::new(inner), excuse)))
    })
}

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    let excuses: [(&str, Excuse); 22] = [
        ("rust-as-ptr-cast-mut", excuses::as_ptr_cast_mut),
        ("rust-assign-op-pattern", excuses::assign_op_pattern),
        ("rust-assigning-clones", excuses::assigning_clones),
        ("rust-explicit-iter-loop", excuses::explicit_iter_loop),
        ("rust-explicit-outlives-requirements", excuses::explicit_outlives_requirements),
        ("rust-get-unwrap", excuses::get_unwrap),
        ("rust-insecure-random", excuses::insecure_random),
        ("rust-macro-metavars-in-unsafe", excuses::macro_metavars_in_unsafe),
        ("rust-manual-bit-width", excuses::manual_bit_width),
        ("rust-manual-inspect", excuses::manual_inspect),
        ("rust-manual-is-multiple-of", excuses::is_multiple_of),
        ("rust-needless-range-loop", excuses::needless_range_loop),
        ("rust-ok-expect", excuses::ok_expect),
        ("rust-redundant-as-str", excuses::redundant_as_str),
        ("rust-seek-to-start-instead-of-rewind", excuses::seek_to_start),
        ("rust-unnecessary-semicolon", excuses::unnecessary_semicolon),
        ("rust-unused-async", excuses::unused_async),
        ("rust-unused-self", excuses::unused_self),
        ("rust-used-underscore-binding", excuses::used_underscore_binding),
        ("rust-used-underscore-items", excuses::used_underscore_items),
        ("rust-while-immutable-condition", excuses::while_immutable_condition),
        ("rust-while-let-on-iterator", excuses::while_let_on_iterator),
    ];
    let typed = CheckFactory::with_modifiers(|body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(excusing_typed(Box::new(inner), excuses::iter_count)))
    });
    excuses
        .into_iter()
        .map(|(name, excuse)| (name.to_owned(), excused(excuse)))
        .chain([("rust-iter-count".to_owned(), typed)])
        .collect()
}
