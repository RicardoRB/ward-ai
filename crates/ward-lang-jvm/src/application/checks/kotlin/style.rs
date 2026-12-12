//! Builds the Kotlin checks of the `style` family from their rule bodies: the Checkstyle concepts
//! and KDoc rules that read the tree. Each body names only its `message`.
use crate::domain::checks::kotlin::style::{self, StyleCheck, StyleFind};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

/// The finders of this family, by check name.
const FINDERS: [(&str, StyleFind); 33] = [
    ("kotlin-boolean-complexity", style::boolean_complexity),
    ("kotlin-constructor-grouping", style::constructor_grouping),
    ("kotlin-equals-on-signature-line", style::equals_on_signature_line),
    ("kotlin-hidden-field", style::hidden_field),
    ("kotlin-kdoc-atclause-order", style::kdoc_atclause_order),
    ("kotlin-kdoc-deprecated-tag", style::kdoc_deprecated_tag),
    ("kotlin-kdoc-end-delimiter", style::kdoc_end_delimiter),
    ("kotlin-kdoc-end-of-sentence", style::kdoc_end_of_sentence),
    ("kotlin-kdoc-error-in-throws", style::kdoc_error_in_throws),
    ("kotlin-kdoc-illegal-tag", style::kdoc_illegal_tag),
    ("kotlin-kdoc-references-private-property", style::kdoc_references_private_property),
    ("kotlin-kdoc-throws-order", style::kdoc_throws_order),
    ("kotlin-kdoc-method", style::kdoc_method),
    ("kotlin-kdoc-on-private-function", style::kdoc_on_private_function),
    ("kotlin-kdoc-on-private-property", style::kdoc_on_private_property),
    ("kotlin-kdoc-outdated-param", style::kdoc_outdated_param),
    ("kotlin-kdoc-param-order", style::kdoc_param_order),
    ("kotlin-kdoc-position", style::kdoc_position),
    ("kotlin-kdoc-tags-on-property", style::kdoc_tags_on_property),
    ("kotlin-kdoc-tags-on-type", style::kdoc_tags_on_type),
    ("kotlin-kdoc-type-param", style::kdoc_type_param),
    ("kotlin-left-curly", style::left_curly),
    ("kotlin-magic-number", style::magic_number),
    ("kotlin-missing-kdoc-type", style::missing_kdoc_type),
    ("kotlin-multiple-declarations", style::multiple_declarations),
    (
        "kotlin-one-statement-per-line",
        style::one_statement_per_line,
    ),
    ("kotlin-overload-order", style::overload_order),
    ("kotlin-package-spacing", style::package_spacing),
    ("kotlin-right-curly", style::right_curly),
    ("kotlin-undocumented-member-property", style::undocumented_member_property),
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
