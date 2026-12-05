//! The checks that read the control-flow graphs of a unit.
use crate::domain::checks::dead_store::{DeadStoreCheck, Kind};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([("dead-store".to_owned(), CheckFactory::new(dead_store))])
}

fn dead_store(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let kind = match body.required("kind")?.to_lowercase().as_str() {
        "null" => Kind::Null,
        "shadows_field" => Kind::ShadowsField,
        other => return Err(BodyError::Invalid(format!("'kind': unknown kind {other}"))),
    };
    Ok(BuiltCheck::Unit(Box::new(DeadStoreCheck::new(
        kind,
        body.required("message")?,
    ))))
}
