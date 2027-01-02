//! The factories of the checks on the members of one class.
use crate::domain::checks::annotations::injection;
use crate::domain::checks::concurrency::monitor_fields;
use crate::domain::checks::dates::static_clock_reads;
use crate::domain::checks::equality::object_contracts;
use crate::domain::checks::exceptions::swallowed_interrupts;
use crate::domain::checks::fields::constructor_static_writes;
use crate::domain::checks::names::negative_booleans;
use crate::domain::checks::nullness::console_null;
use crate::domain::checks::serialization::static_transient;
use crate::domain::checks::unused::nested_classes;
use super::typed::{Plain, plain_and_low};

use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

const PLAIN: [Plain; 15] = [
    ("missing-implements-comparable", object_contracts::missing_implements_comparable),
    ("super-call-to-object-method", object_contracts::super_call_to_object_method),
    ("unused-nested-class", nested_classes::unused_nested_class),
    ("time-in-static-initializer", static_clock_reads::time_in_static_initializer),
    ("static-assignment-in-constructor", constructor_static_writes::static_assignment_in_constructor),
    ("synchronize-on-non-final-field", monitor_fields::synchronize_on_non_final_field),
    ("interrupted-exception-swallowed", swallowed_interrupts::interrupted_exception_swallowed),
    ("system-console-null", console_null::system_console_null),
    ("transient-misuse", static_transient::transient_misuse),
    ("static-guarded-by-instance", monitor_fields::static_guarded_by_instance),
    ("javax-inject-on-final-field", injection::javax_inject_on_final_field),
    ("assisted-inject-and-inject", injection::assisted_inject_and_inject),
    ("use-binds", injection::use_binds),
    ("mutable-guice-module", injection::mutable_guice_module),
    ("negative-boolean", negative_booleans::negative_boolean),
];

/// Checks that decide from the name of a superclass as written, so they report with low certainty.
const NAMED: [Plain; 1] = [
    ("throwable-equals-hash-code", object_contracts::throwable_equals_hash_code),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    plain_and_low(&PLAIN, &NAMED)
}
