//! Builds the Kotlin checks of detekt's rule sets for potential bugs and coroutines, the ones that
//! read statements, ranges and type facts.
use crate::domain::checks::kotlin::bugs::nullness::{Operation, nullable_operation};
use crate::domain::checks::kotlin::bugs::platform::PlatformTypeCheck;
use crate::domain::checks::kotlin::bugs::statements::{
    InvalidRangeCheck, RethrowCatchCheck, UnreachableStatementCheck, UnusedUnaryOperatorCheck,
};
use crate::domain::checks::kotlin::bugs::suspend::redundant_suspend;
use crate::domain::checks::kotlin::bugs::typed::{
    ignored_return_value, map_get_not_null, referential_equality, unreachable_catch, unsafe_cast,
};
use std::collections::BTreeMap;
use ward_analysis_api::domain::types::Nullness;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;

const MESSAGE: &str = "message";

/// The checks of this family, by name.
pub(crate) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = value_checks();
    all.extend(nullability_checks());
    all
}

fn unit(check: impl RuleCheck + 'static) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn entry(
    name: &str,
    build: fn(&RuleBody) -> Result<BuiltCheck, BodyError>,
) -> (String, CheckFactory) {
    (name.to_owned(), CheckFactory::new(build))
}

fn value_checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        entry("kotlin-invalid-range", |body| {
            unit(InvalidRangeCheck {
                message: body.required(MESSAGE)?,
            })
        }),
        entry("kotlin-unreachable-code", |body| {
            unit(UnreachableStatementCheck {
                message: body.required(MESSAGE)?,
            })
        }),
        entry("kotlin-unused-unary-operator", |body| {
            unit(UnusedUnaryOperatorCheck {
                message: body.required(MESSAGE)?,
            })
        }),
        entry("kotlin-referential-equality", |body| {
            let forbidden = body.strings("forbidden-types")?;
            unit(referential_equality(&forbidden, body.required(MESSAGE)?))
        }),
        entry("kotlin-map-get-not-null", |body| {
            unit(map_get_not_null(body.required(MESSAGE)?))
        }),
        entry("kotlin-ignored-return-value", |body| {
            unit(ignored_return_value(
                body.strings("return-value-annotations")?,
                body.strings("ignore-return-value-annotations")?,
                body.required(MESSAGE)?,
            ))
        }),
    ])
}

fn nullability_checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        entry("kotlin-redundant-suspend", |body| {
            unit(redundant_suspend(body.required(MESSAGE)?))
        }),
        entry("kotlin-unnecessary-not-null", |body| {
            nullable(body, Operation::NotNull, Nullness::NonNull)
        }),
        entry("kotlin-unsafe-call-nullable", |body| {
            nullable(body, Operation::NotNull, Nullness::Nullable)
        }),
        entry("kotlin-unnecessary-safe-call", |body| {
            nullable(body, Operation::SafeCall, Nullness::NonNull)
        }),
        entry("kotlin-unsafe-cast", |body| {
            unit(unsafe_cast(body.required(MESSAGE)?))
        }),
        entry("kotlin-unreachable-catch", |body| {
            unit(unreachable_catch(body.required(MESSAGE)?))
        }),
        entry("kotlin-rethrow-catch", |body| {
            unit(RethrowCatchCheck {
                message: body.required(MESSAGE)?,
            })
        }),
        entry("kotlin-platform-type", |body| {
            unit(PlatformTypeCheck {
                message: body.required(MESSAGE)?,
            })
        }),
    ])
}

fn nullable(
    body: &RuleBody,
    operation: Operation,
    wanted: Nullness,
) -> Result<BuiltCheck, BodyError> {
    unit(nullable_operation(
        operation,
        wanted,
        body.required(MESSAGE)?,
    ))
}
