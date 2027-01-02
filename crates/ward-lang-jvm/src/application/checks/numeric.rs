//! The factories of the checks of arithmetic and comparisons by the numeric types.
use super::targets::{hits, spans};
use super::typed::plain;
use crate::domain::checks::numbers::numeric_checks as numeric;
use crate::domain::checks::finder_checks::TypedHitCheck;
use crate::domain::checks::numbers::value_range;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("constant-overflow".to_owned(), plain(numeric::constant_overflow)),
        (
            "float-precision".to_owned(),
            spans(numeric::float_need, numeric::float_precision),
        ),
        (
            "lossy-primitive-compare".to_owned(),
            hits(numeric::lossy_need, numeric::lossy_primitive_compare),
        ),
        (
            "type-range-condition".to_owned(),
            hits(numeric::range_need, numeric::type_range_condition),
        ),
        (
            "value-range-condition".to_owned(),
            plain(value_range::value_range_condition),
        ),
        (
            "nonnegative-size-comparison".to_owned(),
            CheckFactory::new(nonnegative_size),
        ),
    ])
}

fn nonnegative_size(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let rule = numeric::Sizes {
        types: body.strings("types")?,
        comparisons: body.strings("comparisons")?,
        array_length: body.boolean_or("array-length", false)?,
    };
    Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
        body.required("message")?,
        numeric::size_need(),
        numeric::nonnegative_size_comparison(rule),
    ))))
}
