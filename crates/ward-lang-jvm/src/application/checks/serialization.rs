//! The factories of the serialization checks.
use super::factories::{Plain, built, message_only, plain_table};
use crate::domain::checks::finder_checks::{Find, TypedCheck, TypedHitCheck};
use crate::domain::checks::serialization::{
    non_serializable, serializable_fields, static_transient, transient_fields,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

const PLAIN: [Plain; 3] = [
    ("transient-misuse", static_transient::transient_misuse),
    ("transient-field-not-restored", serializable_fields::transient_field_not_restored),
    ("bad-serializable-field", serializable_fields::bad_serializable_field),
];

const FINDS: [(&str, Find); 1] = [
    ("transient-in-plain-class", transient_fields::TRANSIENT_IN_PLAIN_CLASS),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(FINDS
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find))));
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("non-serializable-class".to_owned(), CheckFactory::new(non_serializable_class)),
        ("non-serializable-value".to_owned(), CheckFactory::new(non_serializable_value)),
        ("non-serializable-write".to_owned(), CheckFactory::new(non_serializable_write)),
        (
            "servlet-field".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    serializable_fields::servlet_field(
                        body.boolean_or("struts", false)?,
                        body.boolean_or("mutable", false)?,
                    ),
                )
            }),
        ),
        (
            "inner-serializable".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    serializable_fields::inner_serializable(body.boolean_or("outer-serializable", false)?),
                )
            }),
        ),
        (
            "static-field-writes".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let types = JavaRegex::new(&body.string_or("types", "")?)
                    .map_err(|error| BodyError::Invalid(error.to_string()))?;
                built(
                    body,
                    serializable_fields::static_field_writes(body.required("mode")?, types.into()),
                )
            }),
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
