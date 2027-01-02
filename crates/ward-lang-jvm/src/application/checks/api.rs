//! The factories of the checks of protocol buffers, restricted APIs, beans and privileged calls.
use super::targets::{hits, spans};
use crate::domain::checks::calls::api_usage as api;
use crate::domain::checks::classes::bean_checks as beans;
use crate::domain::checks::libraries::proto_checks as proto;
use crate::domain::checks::finder_checks::{FindCheck, TypedCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "proto-null-comparison".to_owned(),
            hits(proto::need, proto::proto_null_comparison),
        ),
        (
            "proto-truth-mixed-descriptors".to_owned(),
            spans(proto::need, proto::proto_truth_mixed_descriptors),
        ),
        ("wrong-oneof".to_owned(), hits(proto::need, proto::wrong_oneof)),
        (
            "bundle-deserialization-cast".to_owned(),
            hits(api::bundle_need, api::bundle_deserialization_cast),
        ),
        (
            "privileged-parameter-call".to_owned(),
            hits(beans::privileged_need, beans::privileged_parameter_call),
        ),
        ("restricted-api".to_owned(), CheckFactory::new(restricted_api)),
        ("internal-api-usage".to_owned(), CheckFactory::new(internal_api)),
        ("library-call".to_owned(), CheckFactory::new(library_call)),
        ("invalid-java-bean".to_owned(), CheckFactory::new(invalid_java_bean)),
    ])
}

fn restricted_api(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(api::UnitTypedCheck::new(
        body.required("message")?,
        api::restricted_need(),
        api::restricted_api(),
    ))))
}

fn internal_api(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(api::InternalApiCheck::new(
        body.required("message")?,
    ))))
}

fn library_call(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let written = body.required("mode")?;
    let mode = api::Mode::named(&written)
        .ok_or_else(|| BodyError::Invalid(format!("mode: unknown value {written}")))?;
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        api::library_need(),
        api::library_call(mode),
    ))))
}

fn invalid_java_bean(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let packages = body.optional_strings("packages")?;
    Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
        body.required("message")?,
        beans::invalid_java_bean(packages),
    ))))
}
