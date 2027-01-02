//! The factories of the dates checks.
use super::factories::{Plain, plain_table, typed_finder};
use crate::domain::checks::dates::{
    always_throws, canonical_duration, companion_calls, static_clock_reads, time_from_int,
};
use crate::domain::checks::finder_checks::{TypedCheck, TypedHitCheck};
use crate::domain::checks::numbers::byte_add;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 2] = [
    ("canonical-duration", canonical_duration::canonical_duration),
    ("time-in-static-initializer", static_clock_reads::time_in_static_initializer),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("call-without-companion".to_owned(), CheckFactory::new(call_without_companion)),
        ("always-throws".to_owned(), CheckFactory::new(always_throws)),
        ("time-from-int".to_owned(), typed_finder(byte_add::byte_need, time_from_int::time_from_int)),
    ])
}

fn call_without_companion(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = companion_calls::call_without_companion(
        body.strings("declaring-types")?,
        body.strings("names")?,
        body.strings("companions")?,
        body.boolean_or("divided-part-alone", false)?,
    );
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(body.required("message")?, companion_calls::need(), find))))
}

fn always_throws(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        always_throws::need(),
        always_throws::always_throws(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}
