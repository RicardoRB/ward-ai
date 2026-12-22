//! The factories of the smell checks: swallowed rejections, method limits, flag parameters and
//! commented-out code (#1343).
use crate::domain::checks::smells::commented_out_code::{CommentedOutCodeCheck, ParseFragment};
use crate::domain::checks::smells::flag_parameter::FlagParameterCheck;
use crate::domain::checks::smells::method_limit::MethodLimitCheck;
use crate::domain::checks::smells::swallowed_rejection::SwallowedRejectionCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

fn swallowed_rejection(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(SwallowedRejectionCheck::new(body.required("message")?))))
}

fn method_limit(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(MethodLimitCheck::new(body.integer("max")?, body.required("message")?))))
}

fn flag_parameter(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Project(Box::new(FlagParameterCheck::new(body.required("message")?))))
}

fn commented_out_code(parse: ParseFragment) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(CommentedOutCodeCheck::new(parse, body.required("message")?))))
    })
}

/// The checks of this family by name.
pub(super) fn checks(parse: ParseFragment) -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("node-no-swallowed-rejection".to_owned(), CheckFactory::new(swallowed_rejection)),
        ("node-method-limit".to_owned(), CheckFactory::new(method_limit)),
        ("node-boolean-flag-parameter".to_owned(), CheckFactory::new(flag_parameter)),
        ("node-no-commented-out-code".to_owned(), commented_out_code(parse)),
    ])
}
