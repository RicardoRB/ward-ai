//! The factories of the equality checks.
use super::factories::{Plain, built, hit_finder, message_only, plain_and_low, typed_finder};
use crate::domain::checks::type_compat as compat;
use crate::domain::checks::equality::{
    array_equals, avoid_null, compare_to_zero, comparison_contract as contract, covariant_compare_to,
    enum_comparison, equals_checks as equals, equals_inheritance, equals_null, floating_compare_to,
    hash_code_names, hash_code_pairs, mismatched_members, object_contracts, related_types, suspicious_equals,
    value_class,
};
use crate::domain::checks::equality::equals_inheritance::Mode;
use crate::domain::checks::equality::identity::{
    equality_need, reference_equality, synchronized_need, synchronized_on_type,
};
use crate::domain::checks::equality::related_types::{Comparison, Pair};
use crate::domain::checks::finder_checks::{Find, TypedCheck, TypedFind};
use crate::domain::checks::numbers::byte_add;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::rule::FactNeed;

const PLAIN: [Plain; 7] = [
    ("missing-implements-comparable", object_contracts::missing_implements_comparable),
    ("super-call-to-object-method", object_contracts::super_call_to_object_method),
    ("equals-broken-for-null", equals_null::equals_broken_for_null),
    ("equals-wrong-thing", mismatched_members::equals_wrong_thing),
    ("unchecked-equals-cast", equals::unchecked_equals_cast),
    ("suspicious-equals-name", suspicious_equals::suspicious_equals_name),
    ("covariant-equals", suspicious_equals::covariant_equals),
];

/// Checks that decide from a name as written, so they report with low certainty.
const NAMED: [Plain; 1] = [
    ("throwable-equals-hash-code", object_contracts::throwable_equals_hash_code),
];

const FINDS: [(&str, Find); 1] = [
    ("suspicious-hashcode-name", hash_code_names::SUSPICIOUS_HASH_CODE_NAME),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_and_low(&PLAIN, &NAMED);
    all.extend(FINDS
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find))));
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "equals-on-unrelated-types".to_owned(),
            hit_finder(compat::equals_need, compat::equals_on_unrelated_types),
        ),
        ("value-class-identity".to_owned(), typed_finder(value_class::need, value_class::value_class_identity)),
        ("comparison-contract".to_owned(), typed_finder(contract::need, contract::comparison_contract)),
        ("equals-inheritance".to_owned(), CheckFactory::new(equals_inheritance)),
        ("related-types".to_owned(), CheckFactory::new(related_types)),
        (
            "covariant-compare-to".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    covariant_compare_to::covariant_compare_to(body.boolean_or("abstract-class", false)?),
                )
            }),
        ),
        (
            "equals-avoid-null".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    avoid_null::equals_avoid_null(body.boolean_or("ignore-equals-ignore-case", false)?),
                )
            }),
        ),
        (
            "equals-hash-code".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let kinds = body.optional_strings("kinds")?;
                built(
                    body,
                    hash_code_pairs::equals_hash_code(kinds, body.boolean_or("at-type", false)?),
                )
            }),
        ),
        (
            "incompatible-equals-operand".to_owned(),
            typed_finder(equals::incompatible_need, equals::incompatible_equals_operand),
        ),
        ("synchronized-on-type".to_owned(), identity(synchronized_need, synchronized_on_type)),
        ("reference-equality".to_owned(), identity(equality_need, reference_equality)),
        (
            "compare-to-zero".to_owned(),
            typed_finder(compare_to_zero::compare_need, compare_to_zero::compare_to_zero),
        ),
        (
            "floating-compare-to".to_owned(),
            typed_finder(byte_add::byte_need, floating_compare_to::floating_compare_to),
        ),
        ("array-equals".to_owned(), CheckFactory::new(array_equals)),
        (
            "enum-comparison".to_owned(),
            typed_finder(enum_comparison::calls_and_shapes_need, enum_comparison::enum_comparison),
        ),
    ])
}

fn equals_inheritance(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = Mode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown equals-inheritance mode".to_owned()))?;
    let check = TypedCheck::new(
        body.required("message")?,
        equals_inheritance::need(),
        equals_inheritance::equals_inheritance(mode),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn related_types(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let comparison = Comparison::named(&body.required("comparison")?)
        .ok_or_else(|| BodyError::Invalid("unknown comparison".to_owned()))?;
    let pair = Pair::named(&body.required("pair")?)
        .ok_or_else(|| BodyError::Invalid("unknown pair".to_owned()))?;
    let check = TypedCheck::new(
        body.required("message")?,
        related_types::need(),
        related_types::related_types(comparison, pair),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn identity(need: fn() -> FactNeed, find: fn(BTreeSet<String>) -> TypedFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = TypedCheck::new(
            body.required("message")?,
            need(),
            find(body.strings("types")?),
        );
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

fn array_equals(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mismatch = body.required("mismatch")?;
    let arrays_vs_other = match mismatch.as_str() {
        "array-and-non-array" => true,
        "incompatible-arrays" => false,
        other => {
            return Err(BodyError::Invalid(format!(
                "unknown array-equals mismatch '{other}'"
            )));
        }
    };
    let check = TypedCheck::new(
        body.required("message")?,
        byte_add::byte_need(),
        array_equals::array_equals(arrays_vs_other),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}
