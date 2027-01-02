//! The factories of the checks that judge whether two types can ever match.
use super::targets::{hits, spans};
use crate::domain::checks::collections::argument_entries as entries;
use crate::domain::checks::casts::cast_checks as casts;
use crate::domain::checks::equality::comparison_contract as contract;
use crate::domain::checks::finder_checks::TypedCheck;
use crate::domain::checks::type_compat as compat;
use crate::domain::checks::equality::value_class;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "equals-on-unrelated-types".to_owned(),
            hits(compat::equals_need, compat::equals_on_unrelated_types),
        ),
        (
            "unrelated-argument".to_owned(),
            spans(compat::lookup_need, compat::unrelated_argument),
        ),
        (
            "incompatible-argument-type".to_owned(),
            hits(compat::lookup_need, compat::incompatible_argument_type),
        ),
        (
            "collection-type-mismatch".to_owned(),
            hits(compat::mismatch_need, compat::collection_type_mismatch),
        ),
        (
            "array-argument-cast".to_owned(),
            spans(casts::array_need, casts::array_argument_cast),
        ),
        (
            "is-instance-of-class".to_owned(),
            spans(casts::instance_class_need, casts::is_instance_of_class),
        ),
        (
            "is-instance-incompatible-type".to_owned(),
            hits(casts::instance_incompatible_need, casts::is_instance_incompatible),
        ),
        (
            "incomparable-element".to_owned(),
            hits(casts::incomparable_need, casts::incomparable_element),
        ),
        (
            "reboxed-value".to_owned(),
            spans(casts::reboxed_need, casts::reboxed_value),
        ),
        (
            "ambiguous-invocation".to_owned(),
            spans(casts::ambiguous_need, casts::ambiguous_invocation),
        ),
        (
            "value-class-identity".to_owned(),
            spans(value_class::need, value_class::value_class_identity),
        ),
        (
            "comparison-contract".to_owned(),
            spans(contract::need, contract::comparison_contract),
        ),
        ("unhashable-key".to_owned(), CheckFactory::new(unhashable_key)),
        ("unconfirmed-cast".to_owned(), CheckFactory::new(unconfirmed_cast)),
        (
            "incompatible-argument".to_owned(),
            CheckFactory::new(incompatible_argument),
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

fn incompatible_argument(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mut parsed = Vec::new();
    for written in body.strings("methods")? {
        let (method, scope) = written.split_once('@').unwrap_or((written.as_str(), ""));
        let only = if scope.is_empty() {
            Default::default()
        } else {
            body.strings(scope)?
        };
        parsed.push(
            entries::Entry::parse(method, only)
                .ok_or_else(|| BodyError::Invalid(format!("methods: invalid entry {written}")))?,
        );
    }
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        entries::need(),
        entries::incompatible_argument(body.strings("declaring-types")?, parsed),
    ))))
}
