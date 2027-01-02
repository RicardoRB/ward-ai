//! Checks that read one file with no shared model: redundant interfaces, collections that are only
//! modified, and instances of classes that hold only static members.
use super::typed::plain;
use crate::domain::checks::imports::qualified_type::QualifiedTypeCheck;
use crate::domain::checks::classes::redundant_interface::redundant_interface;
use crate::domain::checks::classes::static_instantiation::{need, static_class_instantiation};
use crate::domain::checks::imports::static_imports;
use crate::domain::checks::finder_checks::{TypedCheck, TypedHitCheck, TypedHitFind};
use crate::domain::checks::unused::unused_collection::unused_collection_modified;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::rule::FactNeed;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("redundant-interface".to_owned(), plain(redundant_interface)),
        (
            "unused-collection-modified".to_owned(),
            plain(unused_collection_modified),
        ),
        (
            "non-canonical-static-import".to_owned(),
            typed_hits(static_imports::need(), static_imports::non_canonical_static_import),
        ),
        (
            "unnecessary-type-argument".to_owned(),
            typed_hits(static_imports::need(), static_imports::unnecessary_type_argument),
        ),
        (
            "unnecessary-qualified-type".to_owned(),
            CheckFactory::new(unnecessary_qualified_type),
        ),
        (
            "static-class-instantiation".to_owned(),
            CheckFactory::new(static_class_instantiation_check),
        ),
    ])
}

fn static_class_instantiation_check(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        need(),
        static_class_instantiation(),
    ))))
}

/// A check that reports at the places of a typed finder, reading the call and type facts.
pub(super) fn typed_hits(need: FactNeed, build: fn() -> TypedHitFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
            body.required("message")?,
            need.clone(),
            build(),
        ))))
    })
}

fn unnecessary_qualified_type(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let members = if body.boolean_or("own-members", false)? {
        Some(body.required("own-member-message")?)
    } else {
        None
    };
    Ok(BuiltCheck::Unit(Box::new(QualifiedTypeCheck::new(
        body.required("message")?,
        members,
    ))))
}
