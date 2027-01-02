//! The check of a call that needs the call of its companion part nearby.
use crate::domain::checks::dates::companion_calls;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use crate::domain::checks::finder_checks::TypedCheck;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([("call-without-companion".to_owned(), CheckFactory::new(call_without_companion))])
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
