//! The factories of the calls checks.
use super::factories::{Plain, hit_finder, message_only, plain_table, typed_finder};
use crate::domain::checks::calls::{
    api_usage as api, argument_selection, auto_value_order, call_facts, compile_time_constant,
    dropped_result_set, function_checks as functions, jdk8_api, long_conversion, message_templates,
    pure_calls, result_checks as results, static_through_instance, symbol_calls as calls, target_facts as
        facts, typed_arguments, typed_scope, varargs_arrays, varargs_conditional, vm_termination,
};
use crate::domain::checks::calls::call_match::{CallContext, Criteria, Exempt, finder, need};
use crate::domain::checks::finder_checks::{Find, TypedCheck, TypedFind, TypedHitCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

const PLAIN: [Plain; 10] = [
    ("auto-value-order", auto_value_order::auto_value_order),
    ("almost-exhaustive-test-parameter", calls::almost_exhaustive_test_parameter),
    ("boolean-parameter", calls::boolean_parameter),
    ("can-ignore-return-value-suggester", calls::can_ignore_return_value_suggester),
    ("do-not-mock-auto-value", calls::do_not_mock_auto_value),
    ("cannot-mock-final-class", calls::cannot_mock_final_class),
    ("direct-invocation-on-mock", calls::direct_invocation_on_mock),
    ("wakelock-released-dangerously", calls::wakelock_released_dangerously),
    ("strongly-type-time", calls::strongly_type_time),
    ("unsafe-finalization", calls::unsafe_finalization),
];

const FINDS: [(&str, Find); 1] = [
    (
        "terminate-vm",
        |root, unit| {
            vm_termination::terminate_vm()(root, unit)
        },
    ),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(FINDS
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find))));
    all.extend(first_factories());
    all.extend(second_factories());
    all
}

fn first_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("bundle-deserialization-cast".to_owned(), hit_finder(api::bundle_need, api::bundle_deserialization_cast)),
        ("restricted-api".to_owned(), CheckFactory::new(restricted_api)),
        ("internal-api-usage".to_owned(), CheckFactory::new(internal_api)),
        ("library-call".to_owned(), CheckFactory::new(library_call)),
        ("null-optional".to_owned(), typed_finder(typed_arguments::need, typed_arguments::null_optional)),
        ("stream-to-iterable".to_owned(), typed_finder(typed_arguments::need, typed_arguments::stream_to_iterable)),
        (
            "lenient-format".to_owned(),
            hit_finder(message_templates::lenient_need, message_templates::lenient_format),
        ),
        (
            "varargs-conditional".to_owned(),
            typed_finder(varargs_conditional::conditional_need, varargs_conditional::varargs_conditional),
        ),
        (
            "invalid-log-message-format".to_owned(),
            hit_finder(message_templates::log_need, message_templates::invalid_log_message_format),
        ),
        (
            "joda-to-self".to_owned(),
            typed_finder(crate::domain::checks::calls::call_match::need, pure_calls::joda_to_self),
        ),
        ("ignored-pure-call".to_owned(), CheckFactory::new(ignored_pure_call)),
        (
            "argument-selection-defect-checker".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(body.required("message")?, argument_selection::need(), argument_selection::swapped_arguments()))))
            }),
        ),
        (
            "format-string-annotation".to_owned(),
            typed_finder(facts::format_string_need, facts::format_string_annotation),
        ),
        (
            "private-security-contract-proto-access".to_owned(),
            typed_finder(
                facts::proto_access_need,
                facts::private_security_contract_proto_access,
            ),
        ),
        ("from-temporal-accessor".to_owned(), hit_finder(facts::temporal_need, facts::from_temporal_accessor)),
        ("to-array-cast".to_owned(), typed_finder(facts::to_array_need, facts::to_array_cast)),
        ("do-not-mock".to_owned(), typed_finder(facts::do_not_mock_need, facts::do_not_mock)),
        (
            "parameter-string-comparison".to_owned(),
            typed_finder(facts::string_comparison_need, facts::parameter_string_comparison),
        ),
        ("boxing-comparator".to_owned(), typed_finder(functions::need, functions::boxing_comparator)),
        ("mock-illegal-throws".to_owned(), typed_finder(functions::need, functions::mock_illegal_throws)),
        (
            "int-argument-to-float".to_owned(),
            typed_finder(long_conversion::int_need, long_conversion::int_widened_to_float),
        ),
        ("long-argument-conversion".to_owned(), CheckFactory::new(long_argument_conversion)),
        ("ignored-result".to_owned(), CheckFactory::new(ignored_result)),
        (
            "proto-string-equality".to_owned(),
            typed_finder(results::proto_string_need, results::proto_string_equality),
        ),
        ("vararg-primitive-array".to_owned(), typed_finder(results::vararg_need, results::vararg_primitive_array)),
        (
            "confusing-argument-to-varargs-method".to_owned(),
            hit_finder(results::vararg_need, results::confusing_vararg),
        ),
        ("call-match".to_owned(), CheckFactory::new(call_match)),
        ("call-facts".to_owned(), CheckFactory::new(call_facts)),
        (
            "unnecessary-varargs-array".to_owned(),
            typed_finder(varargs_arrays::varargs_need, varargs_arrays::unnecessary_varargs_array),
        ),
        ("jdk8-api".to_owned(), CheckFactory::new(jdk8_api)),
        ("static-qualified-using-expression".to_owned(), CheckFactory::new(static_qualified)),
        (
            "compile-time-constant".to_owned(),
            typed_finder(compile_time_constant::constant_need, compile_time_constant::compile_time_constant),
        ),
        (
            "check-result-set".to_owned(),
            typed_finder(dropped_result_set::calls_need, dropped_result_set::check_result_set),
        ),
    ])
}

fn second_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("repeated-call-argument".to_owned(), CheckFactory::new(repeated_call_argument)),
        ("method-outside-scope".to_owned(), CheckFactory::new(method_outside_scope)),
    ])
}

fn restricted_api(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(api::UnitTypedCheck::new(
        body.required("message")?,
        api::restricted_need(),
        api::restricted_api(),
    ))))
}

fn internal_api(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(api::InternalApiCheck::new(
        body.required("message")?,
    ))))
}

fn library_call(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let written = body.required("mode")?;
    let mode = api::Mode::named(&written)
        .ok_or_else(|| BodyError::Invalid(format!("mode: unknown value {written}")))?;
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        api::library_need(),
        api::library_call(mode),
    ))))
}

fn ignored_pure_call(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = pure_calls::ignored_pure_call(call_finder(body)?);
    let check = TypedCheck::new(
        body.required("message")?,
        crate::domain::checks::calls::call_match::need(),
        find,
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn call_finder(body: &RuleBody) -> Result<TypedFind, BodyError> {
    let criteria = Criteria {
        declaring_types: body.optional_strings("declaring-types")?,
        names: body.optional_strings("names")?,
        receiver_types: body.optional_strings("receiver-types")?,
        receiver_array: body.boolean_or("receiver-array", false)?,
        text: pattern(body, "text")?.into(),
        spaced_text: pattern(body, "spaced-text")?.into(),
        ignored: body.boolean_or("ignored", false)?,
        argument_types: body.optional_strings("argument-types")?,
        any_argument_types: body.optional_strings("any-argument-types")?,
        argument_primitive_array: body.boolean_or("argument-primitive-array", false)?,
        not_on_library_result: body.optional_strings("not-on-library-result")?,
        exempt: exempt(body)?,
    };
    let context = CallContext {
        inside: body.optional_strings("inside")?,
        not_inside: body.optional_strings("not-inside")?,
    };
    Ok(finder(criteria, context))
}

fn pattern(body: &RuleBody, key: &str) -> Result<JavaRegex, BodyError> {
    let text = body.string_or(key, "")?;
    JavaRegex::new(&text).map_err(|error| BodyError::Invalid(format!("{key}: {}", error.reason())))
}

fn exempt(body: &RuleBody) -> Result<Exempt, BodyError> {
    let name = body.string_or("exempt", "")?;
    Exempt::named(&name).ok_or_else(|| BodyError::Invalid(format!("exempt: unknown shape '{name}'")))
}

fn long_argument_conversion(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        long_conversion::long_need(),
        long_conversion::long_widened_to(body.required("to")?),
    ))))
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

fn call_match(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let need = exempt(body)?.extend(need());
    let check = TypedCheck::new(body.required("message")?, need, call_finder(body)?);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn call_facts(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let criteria = call_facts::Criteria {
        declaring_types: body.optional_strings("declaring-types")?,
        names: body.optional_strings("names")?,
        parameter_lists: body.optional_strings("parameter-lists")?,
        method_annotations: body.optional_strings("method-annotations")?,
        declaring_annotations: body.optional_strings("declaring-annotations")?,
        receiver_ancestors: body.optional_strings("receiver-ancestors")?,
        text: pattern(body, "text")?,
        ignored: body.boolean_or("ignored", false)?,
        outside_resource: body.boolean_or("outside-resource", false)?,
        exempt: exempt(body)?,
    };
    let check = TypedCheck::new(
        body.required("message")?,
        criteria.exempt.extend(call_facts::need()),
        call_facts::finder(criteria),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn jdk8_api(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let release = body.integer("java-release")?;
    let check = TypedHitCheck::new(
        body.required("message")?,
        jdk8_api::jdk8_need(),
        jdk8_api::jdk8_api(i64::try_from(release).unwrap_or(i64::MAX)),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn static_qualified(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        static_through_instance::static_qualified_need(),
        static_through_instance::static_qualified_using_expression(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn repeated_call_argument(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = typed_scope::repeated_call_argument(
        body.strings("declaring-types")?,
        &body.strings("names")?,
    );
    let check = TypedCheck::new(
        body.required("message")?,
        typed_scope::repeated_need(),
        find,
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn method_outside_scope(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find =
        typed_scope::method_outside_scope(body.strings("annotations")?, body.strings("scopes")?);
    let check = TypedCheck::new(body.required("message")?, typed_scope::scope_need(), find);
    Ok(BuiltCheck::Unit(Box::new(check)))
}
