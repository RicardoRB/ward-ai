//! The factories of the exceptions checks.
use super::factories::{Plain, message_only, plain_table, typed_finder};
use crate::domain::checks::exceptions::{
    broad_throws, catch_throws, catch_variables, constructor_throws, exception_flow, identical_catches,
    illegal_catch, swallowed_interrupts, symbol_throws as throws, throws_count,
};
use crate::domain::checks::finder_checks::{Find, FindCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 7] = [
    ("interrupted-exception-swallowed", swallowed_interrupts::interrupted_exception_swallowed),
    ("exception-flow", exception_flow::exception_flow),
    ("throws-exception", broad_throws::throws_exception),
    ("constructor-throw", constructor_throws::constructor_throw),
    ("exception-throw-without-context", catch_throws::exception_throw_without_context),
    ("cause-message-of-same-type", catch_throws::cause_message_of_same_type),
    ("identical-catch-branches", identical_catches::identical_catch_branches),
];

const FINDS: [(&str, Find); 1] = [
    ("avoid-reassigning-catch-variables", catch_variables::AVOID_REASSIGNING_CATCH_VARIABLES),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(FINDS
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find))));
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("catching-unchecked".to_owned(), typed_finder(throws::need, throws::catching_unchecked)),
        (
            "checked-exception-not-thrown".to_owned(),
            typed_finder(throws::need, throws::checked_exception_not_thrown),
        ),
        (
            "use-correct-exception-logging".to_owned(),
            typed_finder(
                exception_flow::logging_need,
                exception_flow::use_correct_exception_logging,
            ),
        ),
        (
            "illegal-catch".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let check = FindCheck::new(
                    body.required("message")?,
                    illegal_catch::illegal_catch(body.strings("illegal-classes")?),
                );
                Ok(BuiltCheck::Unit(Box::new(check)))
            }),
        ),
        (
            "throws-count".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let max = body.integer("max")?;
                let find =
                    throws_count::throws_count(max, body.boolean_or("ignore-private-methods", false)?);
                let message = body.required("message")?.replace("{max}", &max.to_string());
                Ok(BuiltCheck::Unit(Box::new(FindCheck::new(message, find))))
            }),
        ),
    ])
}
