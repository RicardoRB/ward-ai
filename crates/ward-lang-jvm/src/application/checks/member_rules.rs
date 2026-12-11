//! The factories of the checks on the members of one class.
use super::typed::{Plain, plain};
use crate::domain::checks::member_rules as rules;
use crate::domain::checks::support::{FindBoxed, FindCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 15] = [
    ("missing-implements-comparable", rules::missing_implements_comparable),
    ("super-call-to-object-method", rules::super_call_to_object_method),
    ("unused-nested-class", rules::unused_nested_class),
    ("time-in-static-initializer", rules::time_in_static_initializer),
    ("static-assignment-in-constructor", rules::static_assignment_in_constructor),
    ("synchronize-on-non-final-field", rules::synchronize_on_non_final_field),
    ("interrupted-exception-swallowed", rules::interrupted_exception_swallowed),
    ("system-console-null", rules::system_console_null),
    ("transient-misuse", rules::transient_misuse),
    ("static-guarded-by-instance", rules::static_guarded_by_instance),
    ("javax-inject-on-final-field", rules::javax_inject_on_final_field),
    ("assisted-inject-and-inject", rules::assisted_inject_and_inject),
    ("use-binds", rules::use_binds),
    ("mutable-guice-module", rules::mutable_guice_module),
    ("negative-boolean", rules::negative_boolean),
];

/// Checks that decide from the name of a superclass as written, so they report with low certainty.
const NAMED: [Plain; 1] = [
    ("throwable-equals-hash-code", rules::throwable_equals_hash_code),
];

fn low(build: fn() -> FindBoxed) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = FindCheck::new(body.required("message")?, build()).low();
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all: BTreeMap<String, CheckFactory> =
        PLAIN.into_iter().map(|(name, build)| (name.to_owned(), plain(build))).collect();
    all.extend(NAMED.into_iter().map(|(name, build)| (name.to_owned(), low(build))));
    all
}
