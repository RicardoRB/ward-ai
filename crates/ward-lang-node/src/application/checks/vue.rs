//! The factories of the checks of Vue single-file components.

use crate::domain::checks::layout::{Finder, SpanCheck};
use crate::domain::checks::vue;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};

/// The checks that report the spans a finder returns, by name.
const FINDERS: [(&str, Finder); 3] = [
    ("vue-duplicate-keys", vue::duplicate_component_keys),
    ("vue-reserved-keys", vue::reserved_component_keys),
    ("vue-define-macros-order", vue::out_of_order_macros),
];

fn finder(find: Finder) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(BuiltCheck::Unit(Box::new(SpanCheck::new(find, body.required("message")?)))))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    FINDERS.iter().map(|(name, find)| ((*name).to_owned(), finder(*find))).collect()
}
