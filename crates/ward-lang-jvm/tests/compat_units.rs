//! Direct cases of the type-compatibility checks, run with the type facts of their fixtures.

#[path = "common/fixtures.rs"]
mod fixtures;

use fixtures::assert_typed;
use ward_lang_jvm::domain::checks::collections::argument_entries::{Entry, incompatible_argument};
use ward_lang_jvm::domain::checks::casts::cast_checks as casts;
use ward_lang_jvm::domain::checks::equality::comparison_contract::comparison_contract;
use ward_lang_jvm::domain::checks::type_compat as compat;
use ward_lang_jvm::domain::checks::finder_checks::{TypedFind, TypedHitFind};
use ward_lang_jvm::domain::checks::equality::value_class::value_class_identity;
use std::collections::BTreeSet;

fn hit_spans(find: TypedHitFind) -> TypedFind {
    Box::new(move |root, types| find(root, types).into_iter().map(|h| h.span).collect())
}

#[test]
fn equals_between_different_final_types_is_reported() {
    assert_typed("equals-on-unrelated-types", hit_spans(compat::equals_on_unrelated_types()));
}

#[test]
fn a_lookup_that_can_never_match_an_element_is_reported() {
    assert_typed("gc-unrelated-types", compat::unrelated_argument());
    assert_typed("incompatible-argument-type", hit_spans(compat::incompatible_argument_type()));
    assert_typed("collection-type-mismatch", hit_spans(compat::collection_type_mismatch()));
}

fn entry_check(declaring: &[&str], methods: &[(&str, &[&str])]) -> TypedFind {
    let entries = methods
        .iter()
        .map(|(m, only)| Entry::parse(m, only.iter().map(|s| (*s).to_owned()).collect()).expect("entry"))
        .collect();
    incompatible_argument(declaring.iter().map(|s| (*s).to_owned()).collect(), entries)
}

#[test]
fn an_argument_that_cannot_fit_the_declared_element_is_reported() {
    let all = ["java.util.Collection", "java.util.List", "java.util.Set", "java.util.Map", "java.util.ArrayList", "java.util.HashMap"];
    let maps = ["java.util.Map", "java.util.HashMap"];
    let lists = ["java.util.List", "java.util.ArrayList"];
    let methods: [(&str, &[&str]); 6] = [
        ("containsKey/1:r0:0", &maps),
        ("contains/1:r0:0", &[]),
        ("indexOf/1:r0:0", &lists),
        ("get/1:r0:0", &maps),
        ("containsValue/1:r1:0", &maps),
        ("getOrDefault/2:r0:0", &maps),
    ];
    assert_typed("collection-incompatible-type", entry_check(&all, &methods));
    let fill: [(&str, &[&str]); 2] = [("fill/2:a0:1", &[]), ("fill/4:a0:3", &[])];
    assert_typed("array-fill-incompatible-type", entry_check(&["java.util.Arrays"], &fill));
    let entry = Entry::parse("indexOf/1:r0:0", BTreeSet::new()).expect("entry");
    assert_eq!((entry.arity, entry.from_receiver, entry.source, entry.value), (1, true, 0, 0));
    let array = Entry::parse("fill/4:a0:3", BTreeSet::new()).expect("entry");
    assert_eq!((array.arity, array.from_receiver, array.source, array.value), (4, false, 0, 3));
    assert!(Entry::parse("broken", BTreeSet::new()).is_none());
}

#[test]
fn casts_and_class_tests_that_cannot_hold_are_reported() {
    assert_typed("collection-to-array-safe-parameter", casts::array_argument_cast());
    assert_typed("is-instance-of-class", casts::is_instance_of_class());
    assert_typed("is-instance-incompatible-type", hit_spans(casts::is_instance_incompatible()));
    assert_typed("bc-unconfirmed-cast", casts::unconfirmed_cast(false));
    assert_typed("bc-unconfirmed-cast-of-return-value", casts::unconfirmed_cast(true));
}

#[test]
fn sorted_and_hashed_collections_of_unfit_keys_are_reported() {
    assert_typed("incomparable", hit_spans(casts::incomparable_element()));
    assert_typed("he-use-of-unhashable-class", casts::unhashable_key(casts::Use::Creation));
    assert_typed(
        "he-signature-declares-hashing-of-unhashable-class",
        casts::unhashable_key(casts::Use::Signature),
    );
}

#[test]
fn identity_of_value_classes_and_ambiguous_calls_are_reported() {
    assert_typed("value-class-identity", value_class_identity());
    assert_typed("ia-ambiguous-invocation-of-inherited-or-outer-method", casts::ambiguous_invocation());
}

#[test]
fn a_comparison_that_never_returns_zero_is_reported() {
    assert_typed("comparison-contract-violated", comparison_contract());
}
