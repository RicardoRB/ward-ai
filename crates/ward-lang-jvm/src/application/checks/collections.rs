//! The factories of the collections checks.
use super::factories::{Plain, built, find_check, hit_finder, plain_table, typed_finder};
use crate::domain::checks::type_compat as compat;
use crate::domain::checks::collections::{
    argument_entries as entries, array_calls, arrays, covariant_store, entry_set_reuse, enum_collections,
    keyset_lookup, modified_in_loop, null_returns, put_if_absent,
};
use crate::domain::checks::finder_checks::TypedCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 4] = [
    ("put-if-absent-ignored", put_if_absent::put_if_absent_ignored),
    ("keyset-lookup", keyset_lookup::keyset_lookup),
    ("return-empty-collection", null_returns::return_empty_collection),
    ("entry-set-reuse", entry_set_reuse::entry_set_reuse),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("modify-collection-in-loop".to_owned(), CheckFactory::new(modify_collection_in_loop)),
        ("unrelated-argument".to_owned(), typed_finder(compat::lookup_need, compat::unrelated_argument)),
        (
            "incompatible-argument-type".to_owned(),
            hit_finder(compat::lookup_need, compat::incompatible_argument_type),
        ),
        (
            "collection-type-mismatch".to_owned(),
            hit_finder(compat::mismatch_need, compat::collection_type_mismatch),
        ),
        ("incompatible-argument".to_owned(), CheckFactory::new(incompatible_argument)),
        (
            "covariant-array-store".to_owned(),
            CheckFactory::new(|body| find_check(body, covariant_store::covariant_store())),
        ),
        (
            "array-range".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let name = body.required("mode")?;
                let mode = arrays::Mode::named(&name)
                    .ok_or_else(|| BodyError::Invalid(format!("unknown array-range mode '{name}'")))?;
                built(body, arrays::array_range(mode))
            }),
        ),
        ("array-receiver-call".to_owned(), CheckFactory::new(array_receiver_call)),
        (
            "use-enum-collections".to_owned(),
            typed_finder(enum_collections::shapes_need, enum_collections::use_enum_collections),
        ),
    ])
}

fn modify_collection_in_loop(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedCheck::new(
        body.required("message")?,
        modified_in_loop::modification_need(),
        modified_in_loop::modify_collection_in_loop(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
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

fn array_receiver_call(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = array_calls::array_receiver_call(body.required("method")?, body.integer("arguments")?);
    let check = TypedCheck::new(body.required("message")?, array_calls::array_receiver_need(), find);
    Ok(BuiltCheck::Unit(Box::new(check)))
}
