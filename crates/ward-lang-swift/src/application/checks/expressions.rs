//! The checks on conditions and expressions.
use super::factories::finder;
use crate::domain::checks::nil_coalescing::RedundantNilCoalescing;
use crate::domain::checks::expressions::WeakRandom;
use crate::domain::checks::conditions;
use crate::domain::checks::discardable;
use crate::domain::checks::expressions;
use crate::domain::checks::optional_booleans;
use crate::domain::checks::optional_collections;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("swift-control-statement".to_owned(), finder(conditions::control_statement)),
        ("swift-redundant-discardable-let".to_owned(), finder(discardable::redundant_discardable_let)),
        ("swift-unnecessary-parentheses".to_owned(), finder(conditions::unnecessary_parentheses)),
        ("swift-duplicate-conditions".to_owned(), finder(conditions::duplicate_conditions)),
        ("swift-duplicated-dictionary-key".to_owned(), finder(conditions::duplicated_dictionary_key)),
        ("swift-blanket-disable-command".to_owned(), finder(conditions::blanket_disable_command)),
        ("swift-discouraged-optional-collection".to_owned(), finder(optional_collections::discouraged_optional_collection)),
        ("swift-discouraged-optional-boolean".to_owned(), finder(optional_booleans::discouraged_optional_boolean)),
        ("swift-anonymous-argument-in-multiline-closure".to_owned(), finder(expressions::anonymous_argument)),
        ("swift-void-function-in-ternary".to_owned(), finder(expressions::void_function_in_ternary)),
        ("swift-unnecessary-nil-check-with-type-test".to_owned(), finder(conditions::unnecessary_nil_check_with_type_test)),
        ("swift-redundant-nil-coalescing".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(RedundantNilCoalescing { message })))
        })),
        ("swift-weak-random".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(WeakRandom { message })))
        })),
    ]
}
