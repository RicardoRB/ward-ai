//! The factories of the symbol checks: members compared with each other, usage of a class's own
//! names, and the checked exceptions of a block.
use super::typed::plain;
use crate::domain::checks::{calls::argument_selection, tests::cannot_mock_method};
use crate::domain::checks::finder_checks::{TypedCheck, TypedFind};
use crate::domain::checks::{calls::symbol_calls as calls, inheritance::symbol_members as members, exceptions::symbol_throws as throws, unused::symbol_usage as usage};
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
        ("almost-exhaustive-test-parameter".to_owned(), plain(calls::almost_exhaustive_test_parameter)),
        ("boolean-parameter".to_owned(), plain(calls::boolean_parameter)),
        ("can-ignore-return-value-suggester".to_owned(), plain(calls::can_ignore_return_value_suggester)),
        ("do-not-mock-auto-value".to_owned(), plain(calls::do_not_mock_auto_value)),
        ("cannot-mock-final-class".to_owned(), plain(calls::cannot_mock_final_class)),
        ("direct-invocation-on-mock".to_owned(), plain(calls::direct_invocation_on_mock)),
        ("wakelock-released-dangerously".to_owned(), plain(calls::wakelock_released_dangerously)),
        ("strongly-type-time".to_owned(), plain(calls::strongly_type_time)),
        ("unsafe-finalization".to_owned(), plain(calls::unsafe_finalization)),
        ("argument-selection-defect-checker".to_owned(), CheckFactory::new(|body: &RuleBody| {
            Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(body.required("message")?, argument_selection::need(), argument_selection::swapped_arguments()))))
        })),
        ("cannot-mock-method".to_owned(), CheckFactory::new(|body: &RuleBody| {
            Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(body.required("message")?, cannot_mock_method::need(), cannot_mock_method::mocked_final_or_static_method()))))
        })),
        ("catching-unchecked".to_owned(), typed(throws::catching_unchecked)),
        ("checked-exception-not-thrown".to_owned(), typed(throws::checked_exception_not_thrown)),
    ])
}
