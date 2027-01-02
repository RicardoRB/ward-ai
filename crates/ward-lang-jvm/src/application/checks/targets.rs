//! The factories of the checks that judge calls by their resolved targets and argument types.
use super::typed::plain;
use crate::domain::checks::calls::call_match;
use crate::domain::checks::shapes::compact_accessor::compact_constructor_accessor;
use crate::domain::checks::tests::assert_types;
use crate::domain::checks::calls::function_checks as functions;
use crate::domain::checks::libraries::generated_types as generated;
use crate::domain::checks::casts::instance_checks as instances;
use crate::domain::checks::numbers::long_conversion;
use crate::domain::checks::inheritance::overload_clash;
use crate::domain::checks::expressions::value_type_checks as values;
use crate::domain::checks::inheritance::method_override;
use crate::domain::checks::finder_checks::{TypedCheck, TypedFind, TypedHitCheck, TypedHitFind};
use crate::domain::checks::equality::equals_checks as equals;
use crate::domain::checks::expressions::expression_checks as expr;
use crate::domain::checks::calls::result_checks as results;
use crate::domain::checks::calls::target_facts as facts;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::rule::FactNeed;

pub(super) fn spans(need: fn() -> FactNeed, build: fn() -> TypedFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| -> Result<BuiltCheck, BodyError> {
        Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
            body.required("message")?,
            need(),
            build(),
        ))))
    })
}

pub(super) fn hits(need: fn() -> FactNeed, build: fn() -> TypedHitFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| -> Result<BuiltCheck, BodyError> {
        Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
            body.required("message")?,
            need(),
            build(),
        ))))
    })
}

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = typed_value_checks();
    all.extend(base_checks());
    all
}

fn base_checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "format-string-annotation".to_owned(),
            spans(facts::format_string_need, facts::format_string_annotation),
        ),
        (
            "private-security-contract-proto-access".to_owned(),
            spans(
                facts::proto_access_need,
                facts::private_security_contract_proto_access,
            ),
        ),
        (
            "from-temporal-accessor".to_owned(),
            hits(facts::temporal_need, facts::from_temporal_accessor),
        ),
        (
            "to-array-cast".to_owned(),
            spans(facts::to_array_need, facts::to_array_cast),
        ),
        (
            "do-not-mock".to_owned(),
            spans(facts::do_not_mock_need, facts::do_not_mock),
        ),
        (
            "parameter-string-comparison".to_owned(),
            spans(facts::string_comparison_need, facts::parameter_string_comparison),
        ),
        (
            "varargs-override-mismatch".to_owned(),
            spans(method_override::need, method_override::varargs_mismatch),
        ),
        (
            "incompatible-assert-arguments".to_owned(),
            CheckFactory::new(incompatible_assert_arguments),
        ),
        (
            "truth-incompatible-type".to_owned(),
            CheckFactory::new(truth_incompatible),
        ),
        (
            "ignored-pure-getter".to_owned(),
            spans(generated::need, generated::ignored_pure_getter),
        ),
        (
            "lite-proto-to-string".to_owned(),
            spans(generated::need, generated::lite_proto_to_string),
        ),
        (
            "lite-enum-value-of".to_owned(),
            spans(generated::need, generated::lite_enum_value_of),
        ),
        (
            "functional-interface-clash".to_owned(),
            spans(overload_clash::need, overload_clash::functional_interface_clash),
        ),
        (
            "unsuitable-hash-key".to_owned(),
            CheckFactory::new(unsuitable_hash_key),
        ),
    ])
}

fn typed_value_checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "boxing-comparator".to_owned(),
            spans(functions::need, functions::boxing_comparator),
        ),
        (
            "mock-illegal-throws".to_owned(),
            spans(functions::need, functions::mock_illegal_throws),
        ),
        (
            "bad-instanceof".to_owned(),
            spans(instances::need, instances::bad_instanceof),
        ),
        (
            "nested-instance-of".to_owned(),
            spans(instances::need, instances::nested_instance_of),
        ),
        (
            "instance-of-cast-wrong-type".to_owned(),
            spans(instances::need, instances::cast_wrong_type),
        ),
        (
            "zero-bit-mask".to_owned(),
            spans(values::constant_need, values::zero_mask),
        ),
        (
            "int-argument-to-float".to_owned(),
            spans(long_conversion::int_need, long_conversion::int_widened_to_float),
        ),
        (
            "list-remove-ambiguous".to_owned(),
            spans(values::call_need, values::list_remove_ambiguous),
        ),
        (
            "explicit-boxing".to_owned(),
            spans(values::boxing_need, values::explicit_boxing),
        ),
        (
            "enum-if-chain".to_owned(),
            spans(values::enum_need, values::enum_if_chain),
        ),
        (
            "redundant-method-reference".to_owned(),
            spans(values::call_need, values::redundant_method_reference),
        ),
        (
            "default-to-string".to_owned(),
            spans(values::call_need, values::default_to_string),
        ),
        (
            "long-argument-conversion".to_owned(),
            CheckFactory::new(long_argument_conversion),
        ),
        (
            "ignored-result".to_owned(),
            CheckFactory::new(ignored_result),
        ),
        (
            "proto-string-equality".to_owned(),
            spans(results::proto_string_need, results::proto_string_equality),
        ),
        (
            "vararg-primitive-array".to_owned(),
            spans(results::vararg_need, results::vararg_primitive_array),
        ),
        (
            "confusing-argument-to-varargs-method".to_owned(),
            hits(results::vararg_need, results::confusing_vararg),
        ),
        (
            "unchecked-equals-cast".to_owned(),
            plain(equals::unchecked_equals_cast),
        ),
        (
            "incompatible-equals-operand".to_owned(),
            spans(equals::incompatible_need, equals::incompatible_equals_operand),
        ),
        (
            "compute-if-absent-reference".to_owned(),
            spans(expr::compute_need, expr::compute_if_absent_reference),
        ),
        (
            "ternary-coercion".to_owned(),
            spans(expr::type_need, expr::ternary_coercion),
        ),
        ("casted-argument".to_owned(), CheckFactory::new(casted_argument)),
        (
            "narrowed-read".to_owned(),
            spans(call_match::need, expr::narrowed_read),
        ),
        (
            "pattern-variable-assignment".to_owned(),
            plain(expr::pattern_variable_assignment),
        ),
        (
            "compact-constructor-accessor".to_owned(),
            plain(compact_constructor_accessor),
        ),
    ])
}

fn ignored_result(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        results::ignored_need(),
        results::ignored_result(
            body.optional_strings("types")?,
            body.optional_strings("return-types")?,
            body.optional_strings("handled-by")?,
        ),
    ))))
}

fn casted_argument(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let rule = expr::Cast {
        receiver: body.required("receiver")?,
        method: body.required("method")?,
        cast: body.required("cast")?,
        operand_types: body.strings("operand-types")?,
    };
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        expr::type_need(),
        expr::casted_argument(rule),
    ))))
}

fn long_argument_conversion(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        long_conversion::long_need(),
        long_conversion::long_widened_to(body.required("to")?),
    ))))
}

fn incompatible_assert_arguments(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        assert_types::need(),
        assert_types::incompatible_arguments(body.strings("declaring-types")?, body.strings("names")?),
    ))))
}

fn truth_incompatible(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        assert_types::need(),
        assert_types::truth_incompatible(
            body.strings("declaring-types")?,
            body.strings("equality-names")?,
            body.strings("element-names")?,
        ),
    ))))
}

fn unsuitable_hash_key(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        values::hash_key_need(),
        values::unsuitable_hash_key(body.optional_strings("types")?),
    ))))
}
