//! The factories of the unused checks.
use super::factories::{Plain, built, plain_table, typed_finder};
use crate::domain::checks::unused::{
    anonymous_methods, class_literals, nested_classes, private_members, return_stores, symbol_usage as usage,
    unused_parameters,
};
use crate::domain::checks::unused::dead_store::{DeadStoreCheck, Kind};
use crate::domain::checks::unused::unused_collection::unused_collection_modified;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 13] = [
    ("unused-nested-class", nested_classes::unused_nested_class),
    ("unused-collection-modified", unused_collection_modified),
    ("unused-private-method", private_members::unused_private_method),
    ("dead-store-in-return", return_stores::dead_store_in_return),
    ("unused-class-literal", class_literals::unused_class_literal),
    ("unused-catch-parameter", unused_parameters::unused_catch_parameter),
    ("unused-try-resource", unused_parameters::unused_try_resource),
    ("unused-lambda-parameter", unused_parameters::unused_lambda_parameter),
    ("method-can-be-static", usage::method_can_be_static),
    ("field-can-be-local", usage::field_can_be_local),
    ("initialize-inline", usage::initialize_inline),
    ("immutable-set-for-contains", usage::immutable_set_for_contains),
    ("j-unit-method-invoked", usage::j_unit_method_invoked),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("dead-store".to_owned(), CheckFactory::new(dead_store)),
        (
            "uncallable-anonymous-method".to_owned(),
            typed_finder(anonymous_methods::need, anonymous_methods::uncallable_anonymous_method),
        ),
        (
            "unused-private-field".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let unread = match body.required("mode")?.as_str() {
                    "unread" => true,
                    "unused" => false,
                    other => {
                        return Err(BodyError::Invalid(format!(
                            "unknown unused-private-field mode '{other}'"
                        )));
                    }
                };
                built(body, private_members::unused_private_field(unread))
            }),
        ),
    ])
}

fn dead_store(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let kind = match body.required("kind")?.to_lowercase().as_str() {
        "null" => Kind::Null,
        "shadows_field" => Kind::ShadowsField,
        other => return Err(BodyError::Invalid(format!("'kind': unknown kind {other}"))),
    };
    Ok(BuiltCheck::Unit(Box::new(DeadStoreCheck::new(
        kind,
        body.required("message")?,
    ))))
}
