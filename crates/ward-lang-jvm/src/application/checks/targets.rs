//! The factories of the checks that judge calls by their resolved targets and argument types.
use super::typed::plain;
use crate::domain::checks::compact_accessor::compact_constructor_accessor;
use crate::domain::checks::support::{TypedCheck, TypedFind, TypedHitCheck, TypedHitFind};
use crate::domain::checks::target_facts as facts;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::rule::FactNeed;

pub(super) fn spans(need: fn() -> FactNeed, build: fn() -> TypedFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| -> Result<BuiltCheck, BodyError> {
        Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
            body.required("message")?,
            need(),
            build(),
        ))))
    })
}

pub(super) fn hits(need: fn() -> FactNeed, build: fn() -> TypedHitFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| -> Result<BuiltCheck, BodyError> {
        Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
            body.required("message")?,
            need(),
            build(),
        ))))
    })
}

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "format-string-annotation".to_owned(),
            spans(facts::format_string_need, facts::format_string_annotation),
        ),
        (
            "private-security-contract-proto-access".to_owned(),
            spans(
                facts::proto_access_need,
                facts::private_security_contract_proto_access,
            ),
        ),
        (
            "from-temporal-accessor".to_owned(),
            hits(facts::temporal_need, facts::from_temporal_accessor),
        ),
        (
            "to-array-cast".to_owned(),
            spans(facts::to_array_need, facts::to_array_cast),
        ),
        (
            "do-not-mock".to_owned(),
            spans(facts::do_not_mock_need, facts::do_not_mock),
        ),
        (
            "parameter-string-comparison".to_owned(),
            spans(facts::string_comparison_need, facts::parameter_string_comparison),
        ),
        (
            "compact-constructor-accessor".to_owned(),
            plain(compact_constructor_accessor),
        ),
    ])
}
