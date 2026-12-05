//! Checks that read one file with no shared model: redundant interfaces, collections that are only
//! modified, and instances of classes that hold only static members.
use super::typed::plain;
use crate::domain::checks::redundant_interface::redundant_interface;
use crate::domain::checks::static_instantiation::{need, static_class_instantiation};
use crate::domain::checks::support::TypedCheck;
use crate::domain::checks::unused_collection::unused_collection_modified;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("redundant-interface".to_owned(), plain(redundant_interface)),
        (
            "unused-collection-modified".to_owned(),
            plain(unused_collection_modified),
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
