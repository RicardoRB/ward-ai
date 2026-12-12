//! The factories of the Angular class checks.

use crate::domain::checks::angular;
use crate::domain::checks::layout::{Finder, SpanCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};

/// The checks that report the spans a finder returns, by name.
const FINDERS: [(&str, Finder); 5] = [
    ("node-sort-lifecycle-methods", angular::unsorted_lifecycle_methods),
    ("node-prefer-signal-model", angular::input_output_pairs),
    ("node-component-max-inline-declarations", angular::large_inline_declarations),
    ("node-no-implicit-take-until-destroyed", angular::implicit_take_until_destroyed),
    ("node-no-uncalled-signals", angular::uncalled_signals),
];

fn finder(find: Finder) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(SpanCheck::new(find, body.required("message")?))))
    })
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    FINDERS.iter().map(|(name, find)| ((*name).to_owned(), finder(*find))).collect()
}
