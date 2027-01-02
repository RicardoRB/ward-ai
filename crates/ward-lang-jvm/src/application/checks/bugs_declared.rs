//! The factories of the checks on literals, declarations and operand types of Java bug patterns.
use super::typed::{Plain, plain};
use crate::domain::checks::finder_checks::{TypedCheck, TypedFind};
use crate::domain::checks::{declarations::declaration_bugs, numbers::literal_bugs, expressions::operand_bugs};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::rule::FactNeed;

const PLAIN: [Plain; 19] = [
    ("big-decimal-literal-double", literal_bugs::big_decimal_literal_double),
    ("boxed-primitive-constructor", literal_bugs::boxed_primitive_constructor),
    ("attempted-negative-zero", literal_bugs::attempted_negative_zero),
    ("floating-point-literal-precision", literal_bugs::floating_point_literal_precision),
    ("return-at-the-end-of-void-function", declaration_bugs::return_at_the_end_of_void_function),
    ("redundant-control-flow", declaration_bugs::redundant_control_flow),
    ("empty-top-level-declaration", declaration_bugs::empty_top_level_declaration),
    ("unnecessary-semicolon", declaration_bugs::unnecessary_semicolon),
    ("comparable-and-comparator", declaration_bugs::comparable_and_comparator),
    ("iterable-and-iterator", declaration_bugs::iterable_and_iterator),
    ("mutable-public-array", declaration_bugs::mutable_public_array),
    ("date-format-constant", declaration_bugs::date_format_constant),
    ("constant-field", declaration_bugs::constant_field),
    ("inconsistent-capitalization", declaration_bugs::inconsistent_capitalization),
    ("increment-in-for-loop-and-header", declaration_bugs::increment_in_for_loop_and_header),
    ("type-parameter-unused-in-formals", declaration_bugs::type_parameter_unused_in_formals),
    ("unused-type-parameter", declaration_bugs::unused_type_parameter),
    ("bad-import", declaration_bugs::bad_import),
    ("equals-using-hash-code", declaration_bugs::equals_using_hash_code),
];

type TypedRow = (&'static str, fn() -> FactNeed, fn() -> TypedFind);

const TYPED: [TypedRow; 3] = [
    ("short-circuit-boolean", operand_bugs::operand_need, operand_bugs::short_circuit_boolean),
    ("narrowing-compound-assignment", operand_bugs::operand_need, operand_bugs::narrowing_compound_assignment),
    ("lock-not-before-try", operand_bugs::lock_need, operand_bugs::lock_not_before_try),
];

fn typed(need: fn() -> FactNeed, find: fn() -> TypedFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| -> Result<BuiltCheck, BodyError> {
        let check = TypedCheck::new(body.required("message")?, need(), find());
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all: BTreeMap<String, CheckFactory> =
        PLAIN.into_iter().map(|(name, build)| (name.to_owned(), plain(build))).collect();
    all.extend(TYPED.into_iter().map(|(name, need, find)| (name.to_owned(), typed(need, find))));
    all
}
