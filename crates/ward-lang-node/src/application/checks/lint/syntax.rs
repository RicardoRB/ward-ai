//! The factories of the syntax-only lint checks.

use super::message_only;
use crate::domain::checks::lint::{
    BanTsCommentCheck, DeclarationMergingCheck, EmptySourceCheck, DuplicateConstituentsCheck,
    DuplicateEnumValuesCheck, ExtraNonNullAssertionCheck, MisusedNewCheck, NoExplicitAnyCheck,
    NoNamespaceCheck, NonNullOptionalChainCheck, PreferAsConstCheck, RedundantConstituentsCheck,
    ThisAliasCheck, TripleSlashReferenceCheck, MisleadingReturnTypeCheck, PromiseFunctionAsyncCheck,
    ReadonlyParameterTypesCheck, UnnecessaryTypeArgumentsCheck, UnnecessaryTypeParametersCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The directives whose option the `ban-ts-comment` check reads.
const DIRECTIVES: [&str; 4] = ["ts-check", "ts-expect-error", "ts-ignore", "ts-nocheck"];

fn unit(check: impl ward_analysis_engine::domain::check::RuleCheck + 'static) -> BuiltCheck {
    BuiltCheck::Unit(Box::new(check))
}

fn explicit_any(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(NoExplicitAnyCheck::new(
        body.boolean_or("ignore-rest-args", false)?,
        body.required("message")?,
    )))
}

fn namespace(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(NoNamespaceCheck::new(
        body.boolean_or("allow-declarations", false)?,
        body.boolean_or("allow-definition-files", true)?,
        body.required("message")?,
    )))
}

fn this_alias(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(ThisAliasCheck::new(
        body.boolean_or("allow-destructuring", true)?,
        body.optional_strings("allowed-names")?,
        body.required("message")?,
    )))
}

fn duplicate_constituents(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(DuplicateConstituentsCheck::new(
        body.boolean_or("ignore-unions", false)?,
        body.boolean_or("ignore-intersections", false)?,
        body.required("message")?,
    )))
}

fn triple_slash(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(TripleSlashReferenceCheck::new(
        body.string("lib")?,
        body.string("path")?,
        body.string("types")?,
        body.required("message")?,
    )))
}

fn misused_new(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(unit(MisusedNewCheck::new(
        body.required("class-message")?,
        body.required("interface-message")?,
    )))
}

fn ban_ts_comment(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mut directives = BTreeMap::new();
    for directive in DIRECTIVES {
        if let Some(value) = body.string(directive)? {
            directives.insert(directive.to_owned(), value);
        }
    }
    let format = body
        .string("description-format")?
        .filter(|format| !format.is_empty())
        .map(|format| JavaRegex::new(&format))
        .transpose()
        .map_err(|error| BodyError::Invalid(format!("description-format: {}", error.reason())))?;
    Ok(unit(BanTsCommentCheck::new(
        directives,
        body.integer("minimum-description-length")?,
        format,
        body.required("message")?,
    )))
}

/// The syntax checks by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "node-no-extra-non-null-assertion".to_owned(),
            message_only(ExtraNonNullAssertionCheck::new),
        ),
        (
            "node-no-non-null-asserted-optional-chain".to_owned(),
            message_only(NonNullOptionalChainCheck::new),
        ),
        (
            "node-no-unnecessary-type-parameters".to_owned(),
            message_only(UnnecessaryTypeParametersCheck::new),
        ),
        (
            "node-no-unnecessary-type-arguments".to_owned(),
            message_only(UnnecessaryTypeArgumentsCheck::new),
        ),
        (
            "node-promise-function-async".to_owned(),
            message_only(PromiseFunctionAsyncCheck::new),
        ),
        (
            "node-no-misleading-return-type".to_owned(),
            message_only(MisleadingReturnTypeCheck::new),
        ),
        (
            "node-prefer-readonly-parameter-types".to_owned(),
            message_only(ReadonlyParameterTypesCheck::new),
        ),
        (
            "node-prefer-as-const".to_owned(),
            message_only(PreferAsConstCheck::new),
        ),
        (
            "node-no-duplicate-enum-values".to_owned(),
            message_only(DuplicateEnumValuesCheck::new),
        ),
        (
            "node-no-unsafe-declaration-merging".to_owned(),
            message_only(DeclarationMergingCheck::new),
        ),
        (
            "node-no-redundant-type-constituents".to_owned(),
            message_only(RedundantConstituentsCheck::new),
        ),
        (
            "node-no-explicit-any".to_owned(),
            CheckFactory::new(explicit_any),
        ),
        (
            "node-no-this-alias".to_owned(),
            CheckFactory::new(this_alias),
        ),
        ("node-no-namespace".to_owned(), CheckFactory::new(namespace)),
        (
            "node-no-duplicate-type-constituents".to_owned(),
            CheckFactory::new(duplicate_constituents),
        ),
        (
            "node-no-misused-new".to_owned(),
            CheckFactory::new(misused_new),
        ),
        (
            "node-ban-ts-comment".to_owned(),
            CheckFactory::new(ban_ts_comment),
        ),
        (
            "node-empty-source".to_owned(),
            message_only(EmptySourceCheck::new),
        ),
        (
            "node-triple-slash-reference".to_owned(),
            CheckFactory::new(triple_slash),
        ),
    ])
}
