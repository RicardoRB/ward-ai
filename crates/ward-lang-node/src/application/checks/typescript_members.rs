//! The factories of the checks of TypeScript member signatures.

use crate::domain::checks::typescript_members;
use crate::domain::checks::layout::{Finder, SpanCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};

/// The checks that report the spans a finder returns, by name.
const FINDERS: [(&str, Finder); 3] = [
    ("node-prefer-return-this-type", typescript_members::explicit_class_return),
    ("node-unified-signatures", typescript_members::unifiable_signatures),
    ("node-related-getter-setter-pairs", typescript_members::unrelated_accessor_types),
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
