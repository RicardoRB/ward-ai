//! The factories of the control flow checks.
use super::factories::{Plain, built, find_check, plain_table};
use crate::domain::checks::control_flow::{
    branches, control_braces, empty_ifs, lazy_loops, literal_conditions, loop_allocation, loop_calls,
    loop_concatenation, loop_endings, loop_patterns, loop_variables,
};
use crate::domain::checks::control_flow::non_terminating_loop::NonTerminatingLoopCheck;
use crate::domain::checks::finder_checks::TypedCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 13] = [
    ("concatenation-in-loop", loop_concatenation::concatenation_in_loop),
    ("simplify-boolean-expression", branches::simplify_boolean),
    ("declaration-order", branches::declaration_order),
    ("pattern-compile-in-loop", loop_patterns::pattern_compile_in_loop),
    ("lazy-initialization", lazy_loops::lazy_initialization),
    ("loop-condition", lazy_loops::loop_condition),
    ("private-lambda-field", lazy_loops::private_lambda_field),
    ("useless-void-method", branches::useless_void_method),
    ("preserve-stack-trace", branches::preserve_stack_trace),
    ("jumbled-incrementer", loop_variables::jumbled_incrementer),
    ("control-body-braces", control_braces::control_body_braces),
    ("empty-if", empty_ifs::empty_if),
    ("loop-ends-with-branch", loop_endings::loop_ends_with_branch),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "pattern-compile-in-loop-indirect".to_owned(),
            CheckFactory::new(|body| find_check(body, loop_calls::pattern_compile_in_loop_indirect())),
        ),
        ("non-terminating-loop".to_owned(), CheckFactory::new(non_terminating_loop)),
        ("loop-allocation".to_owned(), CheckFactory::new(loop_allocation_check)),
        (
            "avoid-reassigning-loop-variables".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let modes = (
                    body.string_or("for-reassign", "deny")?,
                    body.string_or("foreach-reassign", "deny")?,
                );
                built(
                    body,
                    loop_variables::avoid_reassigning_loop_variables(modes.0, modes.1),
                )
            }),
        ),
        (
            "fall-through".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    branches::fall_through(body.boolean_or("check-last-group", false)?),
                )
            }),
        ),
        (
            "if-literal".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    literal_conditions::if_literal(body.optional_strings("ignore-magic-numbers")?),
                )
            }),
        ),
        ("for-loop-can-be-foreach".to_owned(), CheckFactory::new(for_loop_can_be_foreach)),
    ])
}

fn non_terminating_loop(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(NonTerminatingLoopCheck::new(
        body.required("message")?,
    ))))
}

fn loop_allocation_check(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        loop_allocation::need(),
        loop_allocation::loop_allocation(),
    ))))
}

fn for_loop_can_be_foreach(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = crate::domain::checks::control_flow::foreach::ForeachCheck::new(body.required("message")?);
    Ok(BuiltCheck::Unit(Box::new(check)))
}
