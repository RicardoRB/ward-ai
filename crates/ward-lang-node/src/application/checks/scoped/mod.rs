//! The factories of the scoped checks.

use crate::domain::checks::scoped::block_var::BlockScopedVarCheck;
use crate::domain::checks::scoped::distance::VariableDistanceCheck;
use crate::domain::checks::scoped::hidden_field::HiddenFieldCheck;
use crate::domain::checks::scoped::imports_shadows::{ShadowCheck, UnusedImportsCheck};
use crate::domain::checks::scoped::localize::LocalizeMetadataCheck;
use crate::domain::checks::scoped::loop_condition::UnmodifiedLoopConditionCheck;
use crate::domain::checks::scoped::names::{
    LabelVarCheck, NamespaceAccessCheck, UnassignedVarsCheck, UnusedParameterCheck,
};
use crate::domain::checks::scoped::prefer_const::PreferConstCheck;
use crate::domain::checks::scoped::redeclare::{RedeclareCheck, RedeclareOptions};
use crate::domain::checks::scoped::support::{Scoped, ViewedCheck};
use crate::domain::checks::scoped::test_names::ConsistentTestNameCheck;
use crate::domain::checks::scoped::type_only::{TypeOnlyExportCheck, TypeOnlyImportCheck};
use crate::domain::checks::scoped::use_before_define::{
    DefineKinds, DefineTypes, UseBeforeDefineCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

fn built<C: ViewedCheck + 'static>(check: C) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(Scoped(check))))
}

/// A factory of a check whose only parameter is its message.
fn message_only<C: ViewedCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| built(build(body.required("message")?)))
}

/// A factory of a check whose parameters are its message and its partial message.
fn two_messages<C: ViewedCheck + 'static>(build: fn(String, String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        built(build(
            body.required("message")?,
            body.required("partial-message")?,
        ))
    })
}

fn redeclare(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let options = RedeclareOptions {
        builtin_globals: body.boolean_or("builtin-globals", false)?,
        ignore_declaration_merge: body.boolean_or("ignore-declaration-merge", false)?,
        environments: body.optional_strings("env")?,
    };
    built(RedeclareCheck::new(
        options,
        body.required("message")?,
        body.required("builtin-message")?,
    ))
}

fn use_before_define(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let kinds = DefineKinds {
        functions: body.boolean_or("functions", false)?,
        classes: body.boolean_or("classes", false)?,
        variables: body.boolean_or("variables", false)?,
    };
    let types = DefineTypes {
        enums: body.boolean_or("enums", false)?,
        typedefs: body.boolean_or("typedefs", false)?,
        ignore_type_references: body.boolean_or("ignore-type-references", false)?,
    };
    built(UseBeforeDefineCheck::new(
        kinds,
        body.boolean_or("allow-named-exports", false)?,
        types,
        body.required("message")?,
    ))
}

fn prefer_const(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(PreferConstCheck::new(
        body.string("destructuring")?.as_deref() == Some("all"),
        body.boolean_or("ignore-read-before-assign", false)?,
        body.required("message")?,
    ))
}

fn hidden_field(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(HiddenFieldCheck::new(
        body.boolean_or("ignore-constructor-parameter", false)?,
        body.boolean_or("ignore-setter", false)?,
        body.required("message")?,
    ))
}

fn unused_parameter(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(UnusedParameterCheck::new(
        body.boolean_or("ignore-rest-siblings", true)?,
        body.required("message")?,
    ))
}

fn variable_distance(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(VariableDistanceCheck::new(
        body.integer("max")?,
        body.required("message")?,
    ))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "node-unused-imports".to_owned(),
            message_only(UnusedImportsCheck::new),
        ),
        (
            "node-no-unmodified-loop-condition".to_owned(),
            message_only(UnmodifiedLoopConditionCheck::new),
        ),
        (
            "node-require-localize-metadata".to_owned(),
            message_only(LocalizeMetadataCheck::new),
        ),
        (
            "node-use-consistent-test-it".to_owned(),
            message_only(ConsistentTestNameCheck::new),
        ),
        (
            "node-block-scoped-var".to_owned(),
            message_only(BlockScopedVarCheck::new),
        ),
        (
            "node-no-shadow".to_owned(),
            message_only(ShadowCheck::new),
        ),
        (
            "node-prefer-const".to_owned(),
            CheckFactory::new(prefer_const),
        ),
        (
            "node-no-unassigned-vars".to_owned(),
            message_only(UnassignedVarsCheck::new),
        ),
        ("node-no-redeclare".to_owned(), CheckFactory::new(redeclare)),
        (
            "node-no-label-var".to_owned(),
            message_only(LabelVarCheck::new),
        ),
        (
            "node-namespace-access".to_owned(),
            message_only(NamespaceAccessCheck::new),
        ),
        (
            "node-hidden-field".to_owned(),
            CheckFactory::new(hidden_field),
        ),
        (
            "node-type-only-import".to_owned(),
            two_messages(TypeOnlyImportCheck::new),
        ),
        (
            "node-type-only-export".to_owned(),
            two_messages(TypeOnlyExportCheck::new),
        ),
        (
            "node-no-use-before-define".to_owned(),
            CheckFactory::new(use_before_define),
        ),
        (
            "node-variable-distance".to_owned(),
            CheckFactory::new(variable_distance),
        ),
        (
            "node-unused-parameter".to_owned(),
            CheckFactory::new(unused_parameter),
        ),
    ])
}
