//! The factories of the casts checks.
use super::factories::{Plain, hit_finder, plain_table, typed_finder};
use crate::domain::checks::casts::{
    cast_checks as casts, instance_checks as instances, listed_casts, record_pattern_types,
    redundant_instanceof,
};
use crate::domain::checks::casts::impossible_conversion::{ImpossibleConversionCheck, Mode as ConversionMode};
use crate::domain::checks::finder_checks::TypedCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 1] = [
    ("record-pattern-type-arguments", record_pattern_types::record_pattern_type_arguments),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("array-argument-cast".to_owned(), typed_finder(casts::array_need, casts::array_argument_cast)),
        ("is-instance-of-class".to_owned(), typed_finder(casts::instance_class_need, casts::is_instance_of_class)),
        (
            "is-instance-incompatible-type".to_owned(),
            hit_finder(casts::instance_incompatible_need, casts::is_instance_incompatible),
        ),
        ("incomparable-element".to_owned(), hit_finder(casts::incomparable_need, casts::incomparable_element)),
        ("reboxed-value".to_owned(), typed_finder(casts::reboxed_need, casts::reboxed_value)),
        ("ambiguous-invocation".to_owned(), typed_finder(casts::ambiguous_need, casts::ambiguous_invocation)),
        ("unhashable-key".to_owned(), CheckFactory::new(unhashable_key)),
        ("unconfirmed-cast".to_owned(), CheckFactory::new(unconfirmed_cast)),
        ("impossible-conversion".to_owned(), CheckFactory::new(impossible_conversion)),
        ("bad-instanceof".to_owned(), typed_finder(instances::need, instances::bad_instanceof)),
        ("nested-instance-of".to_owned(), typed_finder(instances::need, instances::nested_instance_of)),
        ("instance-of-cast-wrong-type".to_owned(), typed_finder(instances::need, instances::cast_wrong_type)),
        ("cast-types".to_owned(), CheckFactory::new(cast_types)),
        (
            "redundant-instanceof".to_owned(),
            typed_finder(redundant_instanceof::instanceof_need, redundant_instanceof::redundant_instanceof),
        ),
    ])
}

fn unhashable_key(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let written = body.required("use")?;
    let usage = casts::Use::named(&written)
        .ok_or_else(|| BodyError::Invalid(format!("use: unknown value {written}")))?;
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        casts::unhashable_need(),
        casts::unhashable_key(usage),
    ))))
}

fn unconfirmed_cast(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        casts::unconfirmed_need(),
        casts::unconfirmed_cast(body.boolean_or("call-result", false)?),
    ))))
}

fn impossible_conversion(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = ConversionMode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown impossible-conversion mode".to_owned()))?;
    Ok(BuiltCheck::Unit(Box::new(ImpossibleConversionCheck::new(
        mode,
        body.required("message")?,
    ))))
}

fn cast_types(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = listed_casts::cast_types(
        body.strings("from")?.into_iter().collect(),
        body.strings("to")?.into_iter().collect(),
    );
    let check = TypedCheck::new(body.required("message")?, listed_casts::cast_need(), find);
    Ok(BuiltCheck::Unit(Box::new(check)))
}
