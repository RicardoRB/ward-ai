//! The checks on names, bindings and what is left unused.
use crate::domain::checks::over_facts::OverFacts;
use super::factories::finder;
use crate::domain::checks::scoped::CaptureVariable;
use crate::domain::checks::flag_callers::FlagParameterCheck;
use crate::domain::checks::scoped::HiddenField;
use crate::domain::checks::scoped::UnusedClosureParameter;
use crate::domain::checks::setter_requirements::UnusedSetterValue;
use crate::domain::checks::default_parameters;
use crate::domain::checks::distance;
use crate::domain::checks::scoped;
use crate::domain::checks::shadowing;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::UnusedParameterCheck;
use ward_analysis_engine::domain::check::VariableDistanceCheck;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory};

/// `swift-unused-definition` reads every file's summary in the whole-run symbols pass, so over one
/// file it finds nothing.
fn whole_run(_root: &SyntaxNode) -> Vec<Span> {
    Vec::new()
}

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("swift-discouraged-default-parameter".to_owned(), finder(default_parameters::discouraged_default_parameter)),
        ("swift-variable-shadowing".to_owned(), finder(shadowing::variable_shadowing)),
        ("swift-unused-definition".to_owned(), finder(whole_run)),
        ("swift-flag-parameter".to_owned(), CheckFactory::new(|body| Ok(BuiltCheck::Project(Box::new(OverFacts(FlagParameterCheck::new(body.required("message")?))))))),
        ("swift-unused-parameter".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(UnusedParameterCheck::new(message, scoped::plain_function))))
        })),
        ("swift-unused-closure-parameter".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(UnusedClosureParameter { message })))
        })),
        ("swift-unused-setter-value".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Project(Box::new(OverFacts(UnusedSetterValue { message }))))
        })),
        ("swift-hidden-field".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(HiddenField { message })))
        })),
        ("swift-capture-variable".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(CaptureVariable { message })))
        })),
        ("swift-variable-distance".to_owned(), CheckFactory::new(|body| {
            let max = body.integer("max")?;
            let message = body.required("message")?;
            let check = VariableDistanceCheck::new(max, message).with_rules(distance::measures_time);
            Ok(BuiltCheck::Unit(Box::new(check)))
        })),
    ]
}
