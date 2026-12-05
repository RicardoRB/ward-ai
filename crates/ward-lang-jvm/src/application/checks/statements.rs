//! The factories of the loop, parameter, condition and throws checks.
use super::typed::{Plain, built, plain, with_limit};
use crate::domain::checks::statements as find;
use ward_analysis_engine::application::rule::{CheckFactory, RuleBody};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    let table: [Plain; 10] = [
        ("array-last-parameter", find::array_last_parameter),
        ("applet-constructor", find::applet_constructor),
        ("throws-exception", find::throws_exception),
        ("jumbled-incrementer", find::jumbled_incrementer),
        ("overriding-thread-run", find::overriding_thread_run),
        ("assert-on-parameter", find::assert_on_parameter),
        ("outer-type-filename", find::outer_type_filename),
        ("required-modifiers", find::required_modifiers),
        ("control-body-braces", find::control_body_braces),
        ("volatile-increment", find::volatile_increment),
    ];
    let mut all: Vec<(String, CheckFactory)> =
        table.into_iter().map(|(name, build)| (name.to_owned(), plain(build))).collect();
    all.push(("avoid-reassigning-loop-variables".to_owned(), CheckFactory::new(|body: &RuleBody| {
        let modes = (body.string_or("for-reassign", "deny")?, body.string_or("foreach-reassign", "deny")?);
        built(body, find::avoid_reassigning_loop_variables(modes.0, modes.1))
    })));
    all.push(("if-literal".to_owned(), CheckFactory::new(|body: &RuleBody| {
        built(body, find::if_literal(body.optional_strings("ignore-magic-numbers")?))
    })));
    all.push(("equals-avoid-null".to_owned(), CheckFactory::new(|body: &RuleBody| {
        built(body, find::equals_avoid_null(body.boolean_or("ignore-equals-ignore-case", false)?))
    })));
    all.push(("boolean-operators".to_owned(), with_limit("max", find::boolean_operators)));
    all
}
