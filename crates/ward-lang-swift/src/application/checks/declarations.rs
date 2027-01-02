//! The checks on declarations, members and access.
use crate::domain::checks::over_facts::OverFacts;
use super::factories::finder;
use crate::domain::checks::types::FinalTestCase;
use crate::domain::checks::unsafe_public::UnsafePublicFunction;
use crate::domain::checks::access;
use crate::domain::checks::accessors;
use crate::domain::checks::declarations;
use crate::domain::checks::members;
use crate::domain::checks::redundant;
use crate::domain::checks::self_references;
use crate::domain::checks::types;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("swift-redundant-self".to_owned(), finder(crate::domain::checks::redundant_self::redundant_self)),
        ("swift-duplicate-imports".to_owned(), finder(declarations::duplicate_imports)),
        ("swift-duplicate-enum-cases".to_owned(), finder(declarations::duplicate_enum_cases)),
        ("swift-for-where".to_owned(), finder(declarations::for_where)),
        ("swift-redundant-internal".to_owned(), finder(members::redundant_internal)),
        ("swift-unneeded-override".to_owned(), finder(redundant::unneeded_override)),
        ("swift-unneeded-synthesized-initializer".to_owned(), finder(redundant::unneeded_synthesized_initializer)),
        ("swift-generic-type-name".to_owned(), finder(declarations::generic_type_name)),
        ("swift-switch-case-on-newline".to_owned(), finder(members::switch_case_on_newline)),
        ("swift-static-over-final-class".to_owned(), finder(members::static_over_final_class)),
        ("swift-redundant-sendable".to_owned(), finder(members::redundant_sendable)),
        ("swift-redundant-void-return".to_owned(), finder(members::redundant_void_return)),
        ("swift-explicit-acl".to_owned(), finder(access::explicit_acl)),
        ("swift-static-operator".to_owned(), finder(crate::domain::checks::operators::static_operator)),
        ("swift-let-var-whitespace".to_owned(), finder(access::let_var_whitespace)),
        ("swift-implicit-return".to_owned(), finder(types::implicit_return)),
        ("swift-nsobject-prefer-isequal".to_owned(), finder(types::nsobject_prefer_isequal)),
        ("swift-valid-ibinspectable".to_owned(), finder(accessors::valid_ibinspectable)),
        ("swift-extension-access-modifier".to_owned(), finder(access::extension_access_modifier)),
        ("swift-prefer-self-in-static-references".to_owned(), finder(self_references::prefer_self_in_static_references)),
        ("swift-final-test-case".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Project(Box::new(OverFacts(FinalTestCase { message }))))
        })),
        ("swift-unsafe-public-function".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(UnsafePublicFunction { message })))
        })),
    ]
}
