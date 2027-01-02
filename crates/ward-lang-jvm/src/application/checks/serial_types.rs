//! The checks about serializable values, immutable classes and annotated overrides.
use super::typed::built;
use crate::domain::checks::classes::immutable_class;
use crate::domain::checks::inheritance::method_override::{self, Criteria};
use crate::domain::checks::serialization::non_serializable;
use crate::domain::checks::finder_checks::{TypedCheck, TypedHitCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "non-serializable-class".to_owned(),
            CheckFactory::new(non_serializable_class),
        ),
        (
            "non-serializable-value".to_owned(),
            CheckFactory::new(non_serializable_value),
        ),
        (
            "non-serializable-write".to_owned(),
            CheckFactory::new(non_serializable_write),
        ),
        (
            "errorprone-immutable".to_owned(),
            CheckFactory::new(errorprone_immutable),
        ),
        (
            "method-override".to_owned(),
            CheckFactory::new(method_override),
        ),
    ])
}

fn non_serializable_class(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
        body.required("message")?,
        non_serializable::class_need(),
        non_serializable::non_serializable_class(),
    ))))
}

fn non_serializable_value(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
        body.required("message")?,
        non_serializable::value_need(),
        non_serializable::non_serializable_value(body.boolean_or("session", false)?),
    ))))
}

fn non_serializable_write(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        non_serializable::value_need(),
        non_serializable::non_serializable_write(),
    ))))
}

fn errorprone_immutable(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(
        body,
        immutable_class::immutable(
            body.optional_strings("annotations")?,
            body.boolean_or("final-only", false)?,
        ),
    )
}

fn method_override(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let criteria = Criteria {
        overridden_annotations: body.strings("overridden-annotations")?,
        required_annotations: body.optional_strings("required-annotations")?,
        require_super_call: body.boolean_or("require-super-call", false)?,
    };
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        method_override::need(),
        method_override::finder(criteria),
    ))))
}
