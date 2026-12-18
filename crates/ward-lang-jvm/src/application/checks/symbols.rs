//! The factories of the symbol checks: members compared with each other, usage of a class's own
//! names, and the checked exceptions of a block.
use super::typed::plain;
use crate::domain::checks::support::{TypedCheck, TypedFind};
use crate::domain::checks::{symbol_members as members, symbol_throws as throws, symbol_usage as usage};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};

fn typed(find: fn() -> TypedFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(body.required("message")?, throws::need(), find()))))
    })
}

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("inconsistent-hash-code".to_owned(), plain(members::inconsistent_hash_code)),
        ("inconsistent-overloads".to_owned(), plain(members::inconsistent_overloads)),
        ("unsynchronized-overrides-synchronized".to_owned(), plain(members::unsynchronized_overrides_synchronized)),
        ("overriding-method-inconsistent-argument-names".to_owned(), plain(members::overriding_method_inconsistent_argument_names)),
        ("redundant-throws".to_owned(), plain(members::redundant_throws)),
        ("exposed-private-type".to_owned(), plain(members::exposed_private_type)),
        ("ambiguous-method-reference".to_owned(), plain(members::ambiguous_method_reference)),
        ("method-can-be-static".to_owned(), plain(usage::method_can_be_static)),
        ("field-can-be-local".to_owned(), plain(usage::field_can_be_local)),
        ("initialize-inline".to_owned(), plain(usage::initialize_inline)),
        ("immutable-set-for-contains".to_owned(), plain(usage::immutable_set_for_contains)),
        ("j-unit-method-invoked".to_owned(), plain(usage::j_unit_method_invoked)),
        ("catching-unchecked".to_owned(), typed(throws::catching_unchecked)),
        ("checked-exception-not-thrown".to_owned(), typed(throws::checked_exception_not_thrown)),
    ])
}
