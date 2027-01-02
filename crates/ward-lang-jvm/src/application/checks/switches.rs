//! The factories of the switches checks.
use super::factories::{Plain, plain_table, typed_finder};
use crate::domain::checks::switches::{enum_switch, redundant_breaks, switch_style};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

const PLAIN: [Plain; 5] = [
    ("unnecessary-break-in-switch", redundant_breaks::unnecessary_break_in_switch),
    ("use-enhanced-switch", switch_style::use_enhanced_switch),
    ("traditional-switch-expression", switch_style::traditional_switch_expression),
    ("when-should-be-used", switch_style::when_should_be_used),
    ("missing-null-case-in-switch", switch_style::missing_null_case_in_switch),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "exhaustive-switch-has-default".to_owned(),
            typed_finder(enum_switch::need, enum_switch::exhaustive_has_default),
        ),
        ("removable-enum-default".to_owned(), typed_finder(enum_switch::need, enum_switch::removable_default)),
        ("non-exhaustive-switch".to_owned(), typed_finder(enum_switch::need, enum_switch::non_exhaustive)),
    ])
}
