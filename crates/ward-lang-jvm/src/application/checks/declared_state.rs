//! The Java checks ported from the declaration and exposure families.
use super::typed::built;
use crate::domain::checks::exposed_state::{self, Criteria};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([("exposed-state".to_owned(), CheckFactory::new(exposed_state))])
}

fn required_pattern(body: &RuleBody, key: &str) -> Result<JavaRegex, BodyError> {
    JavaRegex::new(&body.required(key)?)
        .map_err(|error| BodyError::Invalid(format!("{key}: {}", error.reason())))
}

fn exposed_state(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let criteria = Criteria {
        store: body.boolean_or("store", false)?,
        static_fields: body.boolean_or("static", false)?,
        buffers: body.boolean_or("buffers", false)?,
        types: required_pattern(body, "types")?,
        public_static_method: body.boolean_or("public-static-method", false)?,
    };
    built(body, exposed_state::exposed_state(criteria))
}
