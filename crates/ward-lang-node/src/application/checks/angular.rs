//! The factories of the Angular class checks.

use crate::domain::checks::angular;
use crate::domain::checks::angular_order::{self, SortedDecoratorKeysCheck};
use crate::domain::checks::layout::{Finder, SpanCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

/// The checks that report the spans a finder returns, by name.
const FINDERS: [(&str, Finder); 7] = [
    ("node-sort-lifecycle-methods", angular::unsorted_lifecycle_methods),
    ("node-prefer-signal-model", angular::input_output_pairs),
    ("node-component-max-inline-declarations", angular::large_inline_declarations),
    ("node-no-implicit-take-until-destroyed", angular::implicit_take_until_destroyed),
    ("node-no-uncalled-signals", angular::uncalled_signals),
    ("node-inject-at-top", angular_order::late_injections),
    ("node-reactive-context-must-read-signal", angular_order::idle_reactive_contexts),
];

fn finder(find: Finder) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(SpanCheck::new(find, body.required("message")?))))
    })
}

/// The decorators whose key order a rule option can replace, with the option that names it.
const ORDER_OPTIONS: [(&str, &str); 5] = [
    ("Component", "component"),
    ("Directive", "directive"),
    ("Injectable", "injectable"),
    ("NgModule", "ng-module"),
    ("Pipe", "pipe"),
];

fn sorted_decorator_keys(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let orders = ORDER_OPTIONS
        .iter()
        .map(|(decorator, option)| Ok(((*decorator).to_owned(), body.string_list(option)?)))
        .collect::<Result<Vec<_>, BodyError>>()?;
    let allow = body.boolean_or("allow-unconfigured-properties", true)?;
    Ok(BuiltCheck::Unit(Box::new(SortedDecoratorKeysCheck::new(orders, allow, body.required("message")?))))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all: BTreeMap<String, CheckFactory> =
        FINDERS.iter().map(|(name, find)| ((*name).to_owned(), finder(*find))).collect();
    all.insert("node-sort-keys-in-type-decorator".to_owned(), CheckFactory::new(sorted_decorator_keys));
    all
}
