//! The checks that read the control-flow graphs of a unit.
use crate::domain::checks::unused::dead_store::{DeadStoreCheck, Kind};
use crate::domain::checks::casts::impossible_conversion::{
    ImpossibleConversionCheck, Mode as ConversionMode,
};
use crate::domain::checks::control_flow::non_terminating_loop::NonTerminatingLoopCheck;
use crate::domain::checks::nullness::null_flow::{NullDataflowCheck, Pattern};
use crate::domain::checks::nullness::qualifier_flow::{self, TypeQualifierCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("dead-store".to_owned(), CheckFactory::new(dead_store)),
        ("null-dataflow".to_owned(), CheckFactory::new(null_dataflow)),
        (
            "impossible-conversion".to_owned(),
            CheckFactory::new(impossible_conversion),
        ),
        (
            "non-terminating-loop".to_owned(),
            CheckFactory::new(non_terminating_loop),
        ),
        (
            "type-qualifier".to_owned(),
            CheckFactory::new(type_qualifier),
        ),
    ])
}

fn type_qualifier(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = body.required("mode")?;
    let pattern = qualifier_flow::Pattern::named(&mode)
        .ok_or_else(|| BodyError::Invalid(format!("'mode': unknown mode {mode}")))?;
    Ok(BuiltCheck::Unit(Box::new(TypeQualifierCheck::new(
        pattern,
        body.required("message")?,
    ))))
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

fn null_dataflow(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = body.required("mode")?;
    let pattern = Pattern::named(&mode)
        .ok_or_else(|| BodyError::Invalid(format!("'mode': unknown mode {mode}")))?;
    Ok(BuiltCheck::Unit(Box::new(NullDataflowCheck::new(
        pattern,
        body.required("message")?,
    ))))
}

fn impossible_conversion(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = ConversionMode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown impossible-conversion mode".to_owned()))?;
    Ok(BuiltCheck::Unit(Box::new(ImpossibleConversionCheck::new(
        mode,
        body.required("message")?,
    ))))
}

fn non_terminating_loop(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(NonTerminatingLoopCheck::new(
        body.required("message")?,
    ))))
}
