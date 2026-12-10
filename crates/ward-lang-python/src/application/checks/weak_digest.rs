//! The `weak-digest` check: a call to a weak hash whose digest is used for security.

use crate::domain::checks::weak_digest::WeakDigestCheck;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::Confidence;
use ward_analysis_engine::application::rule::{
    BodyError, BuiltCheck, CheckFactory, RuleBody,
};
use ward_analysis_engine::domain::rule::RuleConfigurationError;

const MIN_CONFIDENCE: &str = "min-confidence";

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([(
        "weak-digest".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let key = body.string_or(MIN_CONFIDENCE, "proven")?;
            let minimum = Confidence::by_key(&key).ok_or_else(|| {
                BodyError::Configuration(RuleConfigurationError::new(format!(
                    "'{MIN_CONFIDENCE}' must be proven or possible, not '{key}'"
                )))
            })?;
            Ok(BuiltCheck::Unit(Box::new(WeakDigestCheck::new(
                body.required("message")?,
                minimum,
            ))))
        }),
    )])
}
