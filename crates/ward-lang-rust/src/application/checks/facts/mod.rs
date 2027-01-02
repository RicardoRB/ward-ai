//! The groups of the checks that read the type facts of Rust files (#681).
mod blocks_and_numbers;
mod expression_types;
mod expressions;
mod gate;
mod parameters;
mod receivers;
mod resolution;
mod resolved;
mod slices_and_formats;
mod typed;
mod usage;

use ward_analysis_engine::application::rule::CheckGroup;

pub(super) fn groups() -> Vec<CheckGroup> {
    vec![
        CheckGroup::new("facts/blocks_and_numbers", blocks_and_numbers::checks()),
        CheckGroup::new("facts/expression_types", expression_types::checks()),
        CheckGroup::new("facts/expressions", expressions::checks()),
        CheckGroup::new("facts/gate", gate::checks()),
        CheckGroup::new("facts/parameters", parameters::checks()),
        CheckGroup::new("facts/receivers", receivers::checks()),
        CheckGroup::new("facts/resolution", resolution::checks()),
        CheckGroup::new("facts/resolved", resolved::checks()),
        CheckGroup::new("facts/slices_and_formats", slices_and_formats::checks()),
        CheckGroup::new("facts/typed", typed::checks()),
        CheckGroup::new("facts/usage", usage::checks()),
    ]
}
