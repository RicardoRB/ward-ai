//! The typed checks of blocks, classes, declarations, structure and bodies.
use crate::domain::checks::annotations::injection_scopes;
use crate::domain::checks::classes::abstract_methods;
use crate::domain::checks::classes::constructors;
use crate::domain::checks::classes::interface_types;
use crate::domain::checks::concurrency::thread_safe_fields;
use crate::domain::checks::control_flow::empty_ifs;
use crate::domain::checks::control_flow::loop_endings;
use crate::domain::checks::declarations::parameter_writes;
use crate::domain::checks::declarations::path_parameters;
use crate::domain::checks::equality::suspicious_equals;
use crate::domain::checks::exceptions::identical_catches;
use crate::domain::checks::exceptions::throws_count;
use crate::domain::checks::expressions::qualified_this;
use crate::domain::checks::fields::explicit_initialization;
use crate::domain::checks::fields::internal_arrays;
use crate::domain::checks::fields::loggers;
use crate::domain::checks::inheritance::constructor_super;
use crate::domain::checks::modifiers::compile_time_constants;
use crate::domain::checks::names::type_name_mismatch;
use crate::domain::checks::names::type_parameter_qualifiers;
use crate::domain::checks::tests::enclosed_runners;
use crate::domain::checks::layout::blocks;

use crate::domain::checks::inheritance::clone_return;


use crate::domain::checks::imports::import_declarations;
use crate::domain::checks::declarations::structure;
use crate::domain::checks::finder_checks::FindCheck;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;
use super::typed::{Plain, built, plain};

/// The checks of these families.
pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    let mut all = Vec::new();
    all.extend(block_checks());
    all.extend(class_checks());
    all.extend(declared_checks());
    all.extend(structure_checks());
    all.extend(body_checks());
    all
}

fn pattern_or(body: &RuleBody, key: &str, fallback: &str) -> Result<JavaRegex, BodyError> {
    let source = body.string_or(key, fallback)?;
    JavaRegex::new(&source).map_err(|error| BodyError::Invalid(format!("'{key}': {error}")))
}

fn block_checks() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "need-braces".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    blocks::need_braces(body.boolean_or("allow-empty-loop-body", false)?),
                )
            }),
        ),
        (
            "avoid-nested-blocks".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    blocks::avoid_nested_blocks(body.boolean_or("allow-in-switch-case", false)?),
                )
            }),
        ),
        (
            "empty-block".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let text_allowed = match body.required("option")?.as_str() {
                    "text" => true,
                    "statement" => false,
                    other => {
                        return Err(BodyError::Invalid(format!(
                            "option must be statement or text, not {other}"
                        )));
                    }
                };
                built(body, blocks::empty_block(text_allowed))
            }),
        ),
        (
            "uncommented-empty-body".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(body, blocks::uncommented_empty_body(body.required("owner")?))
            }),
        ),
        (
            "empty-catch-block".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let find = blocks::empty_catch(
                    pattern_or(body, "comment-format", ".*")?,
                    pattern_or(body, "exception-variable-name", "^$")?,
                );
                built(body, find)
            }),
        ),
        (
            "one-statement-per-line".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    blocks::one_statement_per_line(
                        body.boolean_or("treat-try-resources-as-statement", false)?,
                    ),
                )
            }),
        ),
    ]
}

fn class_checks() -> Vec<(String, CheckFactory)> {
    let table: [Plain; 11] = [
        (
            "call-super-in-constructor",
            constructor_super::call_super_in_constructor,
        ),
        ("suspicious-equals-name", suspicious_equals::suspicious_equals_name),
        ("more-than-one-logger", loggers::more_than_one_logger),
        (
            "empty-method-in-abstract-class",
            abstract_methods::empty_method_in_abstract_class,
        ),
        (
            "inject-on-member-and-constructor",
            injection_scopes::inject_on_member_and_constructor,
        ),
        ("misplaced-scope", injection_scopes::misplaced_scope),
        (
            "method-returns-internal-array",
            internal_arrays::method_returns_internal_array,
        ),
        ("enclosed-runner-tests", enclosed_runners::enclosed_runner_tests),
        ("iterable-path-parameter", path_parameters::iterable_path_parameter),
        ("covariant-equals", suspicious_equals::covariant_equals),
        (
            "type-parameter-qualifier",
            type_parameter_qualifiers::type_parameter_qualifier,
        ),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, build)| (name.to_owned(), plain(build)))
        .collect();
    all.push((
        "avoid-module-import".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let max = body.integer_or("max-allowed-module-imports", 0)?;
            built(
                body,
                import_declarations::avoid_module_import(body.optional_strings("excludes")?, max),
            )
        }),
    ));
    all
}

fn declared_checks() -> Vec<(String, CheckFactory)> {
    let table: [Plain; 5] = [
        (
            "non-final-compile-time-constant",
            compile_time_constants::non_final_compile_time_constant,
        ),
        ("empty-if", empty_ifs::empty_if),
        ("thread-safe-fields", thread_safe_fields::thread_safe_fields),
        ("useless-qualified-this", qualified_this::useless_qualified_this),
        ("type-name-mismatch", type_name_mismatch::type_name_mismatch),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, build)| (name.to_owned(), plain(build)))
        .collect();
    all.push((
        "interface-is-type".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            built(
                body,
                interface_types::interface_is_type(body.boolean_or("allow-marker-interfaces", false)?),
            )
        }),
    ));
    all.push((
        "throws-count".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let max = body.integer("max")?;
            let find =
                throws_count::throws_count(max, body.boolean_or("ignore-private-methods", false)?);
            let message = body.required("message")?.replace("{max}", &max.to_string());
            Ok(BuiltCheck::Unit(Box::new(FindCheck::new(message, find))))
        }),
    ));
    all
}

fn structure_checks() -> Vec<(String, CheckFactory)> {
    let table: [Plain; 7] = [
        ("unused-label", structure::unused_label),
        ("default-label-not-last", structure::default_label_not_last),
        ("missing-switch-default", structure::missing_switch_default),
        ("inner-type-last", structure::inner_type_last),
        ("fields-at-start", structure::fields_at_start),
        ("final-class", structure::final_class),
        (
            "abstract-class-without-abstract-method",
            structure::abstract_class_without_abstract_method,
        ),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, build)| (name.to_owned(), plain(build)))
        .collect();
    all.push((
        "constructors-declaration-grouping".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let by_arity = body.boolean_or("order-by-increasing-parameter-count", false)?;
            built(body, structure::constructors_declaration_grouping(by_arity))
        }),
    ));
    all.push((
        "mutable-exception".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let find = structure::mutable_exception(
                pattern_or(body, "format", "^.*Exception$|^.*Error$|^.*Throwable$")?,
                pattern_or(
                    body,
                    "extended-class-name-format",
                    "^.*Exception$|^.*Error$|^.*Throwable$",
                )?,
            );
            built(body, find)
        }),
    ));
    all
}

fn body_checks() -> Vec<(String, CheckFactory)> {
    let table: [Plain; 6] = [
        ("unnecessary-constructor", constructors::unnecessary_constructor),
        ("loop-ends-with-branch", loop_endings::loop_ends_with_branch),
        ("identical-catch-branches", identical_catches::identical_catch_branches),
        ("clone-return-type", clone_return::clone_return_type),
        ("overwritten-parameter", parameter_writes::overwritten_parameter),
        ("parameter-assignment", parameter_writes::parameter_assignment),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, build)| (name.to_owned(), plain(build)))
        .collect();
    all.push((
        "hide-utility-class-constructor".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            built(
                body,
                constructors::hide_utility_class_constructor(
                    body.optional_strings("ignore-annotated-by")?,
                ),
            )
        }),
    ));
    all.push((
        "explicit-initialization".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            built(
                body,
                explicit_initialization::explicit_initialization(body.boolean_or("only-object-references", false)?),
            )
        }),
    ));
    all
}
