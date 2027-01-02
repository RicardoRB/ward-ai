//! Builds the Kotlin checks of detekt's rule sets for potential bugs and coroutines, the ones that
//! read statements, ranges and type facts.
use crate::domain::checks::kotlin::bugs::nullness::{Operation, nullable_operation};
use crate::domain::checks::kotlin::bugs::nullable_uses::{
    cast_nullable_to_non_nullable, nullable_to_string, unnecessary_not_null_check,
};
use crate::domain::checks::kotlin::bugs::declared::{deprecation, implicit_unit_return_type};
use crate::domain::checks::kotlin::bugs::platform::PlatformTypeCheck;
use crate::domain::checks::kotlin::bugs::{null_checks, raw_strings, redundant_branches};
use crate::domain::checks::finder_checks::{FindCheck, FindBoxed};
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
    all.extend(tree_checks());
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

/// A check that reports `message` at each place `find` returns, from the tree alone.
fn found(body: &RuleBody, find: fn(&ward_analysis_api::domain::ir::SyntaxNode, &ward_analysis_api::domain::ir::SourceUnit) -> Vec<crate::domain::checks::finder_checks::Hit>) -> Result<BuiltCheck, BodyError> {
    let find: FindBoxed = Box::new(find);
    unit(FindCheck::new(body.required(MESSAGE)?, find))
}

fn tree_checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        entry("kotlin-cast-nullable-to-non-null", |body| unit(cast_nullable_to_non_nullable(body.required(MESSAGE)?))),
        entry("kotlin-nullable-to-string", |body| unit(nullable_to_string(body.required(MESSAGE)?))),
        entry("kotlin-unnecessary-not-null-check", |body| unit(unnecessary_not_null_check(body.required(MESSAGE)?))),
        entry("kotlin-implicit-unit-return-type", |body| unit(implicit_unit_return_type(body.required(MESSAGE)?))),
        entry("kotlin-deprecation", |body| unit(deprecation(body.required(MESSAGE)?))),
        entry("kotlin-can-be-non-nullable", |body| found(body, null_checks::can_be_non_nullable)),
        entry("kotlin-use-let", |body| found(body, null_checks::use_let)),
        entry("kotlin-repeated-operand", |body| found(body, redundant_branches::repeated_operand)),
        entry("kotlin-null-check-on-mutable-property", |body| found(body, null_checks::null_check_on_mutable_property)),
        entry("kotlin-redundant-else-in-when", |body| found(body, redundant_branches::redundant_else_in_when)),
        entry("kotlin-raw-string-indentation", |body| found(body, raw_strings::raw_string_indentation)),
    ])
}
