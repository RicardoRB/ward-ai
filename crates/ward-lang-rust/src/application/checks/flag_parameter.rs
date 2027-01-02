//! The check of a public function that branches on a boolean parameter.
use crate::domain::flag_parameter::BooleanFlagParameterCheck;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    let build = CheckFactory::new(|body: &RuleBody| {
        Ok(BuiltCheck::Unit(BooleanFlagParameterCheck::boxed(body.integer("max-lines")?, body.required("message")?)))
    });
    vec![("rust-boolean-flag-parameter".to_owned(), build)]
}
