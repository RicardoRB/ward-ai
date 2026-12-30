//! The factories of the scoped checks.

use ward_analysis_engine::domain::regex::JavaRegex;
use crate::domain::checks::documented::{Documented, DocumentedCheck};
use crate::domain::checks::scoped::delete::DeleteCheck;
use crate::domain::checks::scoped::dangling_name::DanglingNameCheck;
use crate::domain::checks::scoped::reused_regex::ReusedRegexCheck;
use crate::domain::checks::scoped::documented::{FlattenableChainCheck, SingleUseConstantCheck};
use ward_analysis_engine::domain::check::UnresolvedNameCheck;
use crate::domain::checks::scoped::block_var::BlockScopedVarCheck;
use crate::domain::checks::scoped::common_js::CommonJsCheck;
use crate::domain::checks::scoped::distance::VariableDistanceCheck;
use crate::domain::checks::scoped::extend_native::ExtendNativeCheck;
use crate::domain::checks::scoped::use_expect::UseExpectCheck;
use crate::domain::checks::scoped::focused_tests::FocusedTestCheck;
use crate::domain::checks::scoped::hidden_field::HiddenFieldCheck;
use crate::domain::checks::scoped::imports_shadows::{ShadowCheck, UnusedImportsCheck};
use crate::domain::checks::scoped::jsx_key::JsxKeyCheck;
use crate::domain::checks::eslint::functions::PreferRestParamsCheck;
use crate::domain::checks::scoped::local_name::BuiltInNameCheck;
use crate::domain::checks::scoped::localize::LocalizeMetadataCheck;
use crate::domain::checks::scoped::loop_condition::UnmodifiedLoopConditionCheck;
use crate::domain::checks::scoped::loop_function::LoopFunctionCheck;
use crate::domain::checks::scoped::module_state::ModuleStateCheck;
use crate::domain::checks::scoped::names::{
    AssertedNullishCheck, LabelVarCheck, NamespaceAccessCheck, UnassignedVarsCheck, UnusedParameterCheck,
};
use crate::domain::checks::scoped::prefer_const::PreferConstCheck;
use crate::domain::checks::scoped::redeclare::{RedeclareCheck, RedeclareOptions};
use crate::domain::checks::scoped::restricted_globals::{RestrictedGlobal, RestrictedGlobalsCheck};
use crate::domain::checks::scoped::support::{Scoped, ViewedCheck};
use crate::domain::checks::scoped::vue_ref::VueRefOperandCheck;
use crate::domain::checks::scoped::test_names::ConsistentTestNameCheck;
use crate::domain::checks::scoped::type_only::{TypeOnlyExportCheck, TypeOnlyImportCheck};
use crate::domain::checks::scoped::use_before_define::{
    DefineKinds, DefineTypes, UseBeforeDefineCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody, forbidden_node};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::exclude_glob;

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

fn globs(entry: &BTreeMap<String, Vec<String>>, key: &str) -> Result<Vec<JavaRegex>, BodyError> {
    entry
        .get(key)
        .into_iter()
        .flatten()
        .map(|glob| exclude_glob(glob).map_err(|_| BodyError::Invalid(format!("invalid glob \"{glob}\" in '{key}'"))))
        .collect()
}

fn restricted_global(entry: &BTreeMap<String, Vec<String>>) -> Result<RestrictedGlobal, BodyError> {
    if let Some(key) = entry.keys().find(|key| !["name", "message", "paths", "exclude-paths"].contains(&key.as_str())) {
        return Err(BodyError::Invalid(format!("unknown key '{key}' in 'globals'; expected name, message, paths, exclude-paths")));
    }
    let single = |key: &str| entry.get(key).and_then(|values| (values.len() == 1).then(|| values[0].clone()));
    let name = single("name").filter(|name| !name.is_empty()).ok_or_else(|| BodyError::Invalid("each entry of 'globals' needs a 'name' string".to_owned()))?;
    Ok(RestrictedGlobal::new(name, single("message"), globs(entry, "paths")?, globs(entry, "exclude-paths")?))
}

fn restricted_globals(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let globals = body.string_tables("globals")?.iter().map(restricted_global).collect::<Result<Vec<_>, _>>()?;
    built(RestrictedGlobalsCheck::new(globals, body.required("message")?))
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

fn focused_tests(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(FocusedTestCheck::new(
        body.required("member")?,
        body.required("prefix")?,
        body.required("message")?,
    ))
}

fn jsx_key(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(JsxKeyCheck::new(forbidden_node(body, ModifierTable::none())?))
}

fn common_js(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(CommonJsCheck::new(forbidden_node(body, ModifierTable::none())?))
}

fn extend_native(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(ExtendNativeCheck::new(forbidden_node(body, ModifierTable::none())?))
}

fn built_in_name(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(BuiltInNameCheck::new(forbidden_node(body, ModifierTable::none())?))
}

fn prefer_rest_params(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(BuiltInNameCheck::new(PreferRestParamsCheck::new(body.required("message")?)))
}

fn single_use_constant(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(SingleUseConstantCheck::new(forbidden_node(body, ModifierTable::none())?))
}

fn delete(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let listed = forbidden_node(body, ModifierTable::none())?;
    Ok(BuiltCheck::Unit(Box::new(DeleteCheck::new(listed, body.required("message")?))))
}

fn dangling_name(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let listed = forbidden_node(body, ModifierTable::none())?;
    Ok(BuiltCheck::Unit(Box::new(DanglingNameCheck::new(listed, body.required("message")?))))
}

fn reused_regex(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(ReusedRegexCheck::new(forbidden_node(body, ModifierTable::none())?))))
}

fn flattenable_chain(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(FlattenableChainCheck::new(forbidden_node(body, ModifierTable::none())?))
}

/// The unresolved global names, without the reads that only that environment's object serves.
fn environment_global(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let names = body.required("names")?;
    let names = JavaRegex::new(&names).map_err(|error| BodyError::Invalid(error.to_string()))?;
    let unresolved = UnresolvedNameCheck::new(body.required("message")?, names);
    let documented = DocumentedCheck::new(unresolved, Documented::WindowMember);
    Ok(BuiltCheck::Unit(Box::new(documented)))
}

fn use_expect(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(UseExpectCheck::new(forbidden_node(body, ModifierTable::none())?))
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
        ("node-focused-tests".to_owned(), CheckFactory::new(focused_tests)),
        ("node-no-common-js".to_owned(), CheckFactory::new(common_js)),
        ("node-no-extend-native".to_owned(), CheckFactory::new(extend_native)),
        ("node-built-in-name".to_owned(), CheckFactory::new(built_in_name)),
        ("node-single-use-constant".to_owned(), CheckFactory::new(single_use_constant)),
        ("node-delete".to_owned(), CheckFactory::new(delete)),
        ("node-dangling-name".to_owned(), CheckFactory::new(dangling_name)),
        ("node-reused-regex".to_owned(), CheckFactory::new(reused_regex)),
        ("node-flattenable-chain".to_owned(), CheckFactory::new(flattenable_chain)),
        ("node-environment-global".to_owned(), CheckFactory::new(environment_global)),
        ("node-prefer-rest-params".to_owned(), CheckFactory::new(prefer_rest_params)),
        ("node-use-expect".to_owned(), CheckFactory::new(use_expect)),
        ("node-jsx-key-in-iterable".to_owned(), CheckFactory::new(jsx_key)),
        (
            "node-no-module-state".to_owned(),
            message_only(ModuleStateCheck::new),
        ),
        (
            "vue-ref-as-operand".to_owned(),
            message_only(VueRefOperandCheck::new),
        ),
        (
            "node-unused-imports".to_owned(),
            message_only(UnusedImportsCheck::new),
        ),
        (
            "node-no-unmodified-loop-condition".to_owned(),
            message_only(UnmodifiedLoopConditionCheck::new),
        ),
        (
            "node-no-loop-func".to_owned(),
            message_only(LoopFunctionCheck::new),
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
            "node-no-asserted-nullish-coalescing".to_owned(),
            message_only(AssertedNullishCheck::new),
        ),
        (
            "node-no-restricted-globals".to_owned(),
            CheckFactory::new(restricted_globals),
        ),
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
