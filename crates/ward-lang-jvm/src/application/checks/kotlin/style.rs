//! Builds the Kotlin checks of the `style` family from their rule bodies: the Checkstyle concepts
//! and KDoc rules that read the tree. Each body names only its `message`.
use crate::domain::checks::kotlin::style::{self, StyleCheck, StyleFind};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

/// The finders of this family, by check name.
const FINDERS: [(&str, StyleFind); 12] = [
    ("kotlin-constructor-grouping", style::constructor_grouping),
    ("kotlin-hidden-field", style::hidden_field),
    ("kotlin-kdoc-method", style::kdoc_method),
    ("kotlin-kdoc-position", style::kdoc_position),
    ("kotlin-magic-number", style::magic_number),
    ("kotlin-missing-kdoc-type", style::missing_kdoc_type),
    ("kotlin-multiple-declarations", style::multiple_declarations),
    (
        "kotlin-one-statement-per-line",
        style::one_statement_per_line,
    ),
    ("kotlin-overload-order", style::overload_order),
    ("kotlin-undocumented-property", style::undocumented_property),
    ("kotlin-undocumented-function", style::undocumented_function),
    ("kotlin-usage-distance", style::usage_distance),
];

fn build(body: &RuleBody, find: StyleFind) -> Result<BuiltCheck, BodyError> {
    let check = StyleCheck::new(body.required("message")?, find);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

/// The checks of this family, by name.
pub(crate) fn checks() -> BTreeMap<String, CheckFactory> {
    FINDERS
        .iter()
        .map(|&(name, find)| {
            (
                name.to_owned(),
                CheckFactory::new(move |body| build(body, find)),
            )
        })
        .collect()
}
