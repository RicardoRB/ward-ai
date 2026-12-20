//! The factories of the smell checks: swallowed rejections, method limits, flag parameters and
//! commented-out code (#1343).
use crate::domain::checks::smells::commented_out_code::CommentedOutCodeCheck;
use crate::domain::checks::smells::flag_parameter::FlagParameterCheck;
use crate::domain::checks::smells::method_limit::MethodLimitCheck;
use crate::domain::checks::smells::swallowed_rejection::SwallowedRejectionCheck;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SyntaxNode};
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_frontend::{JavaScriptFrontend, TypeScriptFrontend};

fn swallowed_rejection(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(SwallowedRejectionCheck::new(body.required("message")?))))
}

fn method_limit(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(MethodLimitCheck::new(body.integer("max")?, body.required("message")?))))
}

fn flag_parameter(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(FlagParameterCheck::new(body.required("message")?))))
}

/// Parses a fragment of code with the frontend of `language`. Parsing text is no effect.
fn parse_fragment(text: &str, language: AnalysisLanguage, jsx: bool) -> Option<SyntaxNode> {
    match language {
        AnalysisLanguage::JavaScript => JavaScriptFrontend::shape_text(text).ok(),
        _ => TypeScriptFrontend::shape_text(text, jsx).ok(),
    }
}

fn commented_out_code(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(CommentedOutCodeCheck::new(parse_fragment, body.required("message")?))))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("node-no-swallowed-rejection".to_owned(), CheckFactory::new(swallowed_rejection)),
        ("node-method-limit".to_owned(), CheckFactory::new(method_limit)),
        ("node-boolean-flag-parameter".to_owned(), CheckFactory::new(flag_parameter)),
        ("node-no-commented-out-code".to_owned(), CheckFactory::new(commented_out_code)),
    ])
}
