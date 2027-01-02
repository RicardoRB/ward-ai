//! The Java checks that match calls and operand types by the type facts of a file.
use crate::domain::checks::annotations::auto_value_subclasses;
use crate::domain::checks::annotations::warning_suppressions;
use crate::domain::checks::calls::compile_time_constant;
use crate::domain::checks::calls::dropped_result_set;
use crate::domain::checks::calls::jdk8_api;
use crate::domain::checks::calls::static_through_instance;
use crate::domain::checks::calls::varargs_arrays;
use crate::domain::checks::calls::vm_termination;
use crate::domain::checks::casts::listed_casts;
use crate::domain::checks::casts::redundant_instanceof;
use crate::domain::checks::classes::interface_constants;
use crate::domain::checks::classes::singletons;
use crate::domain::checks::collections::array_calls;
use crate::domain::checks::collections::enum_collections;
use crate::domain::checks::dates::time_from_int;
use crate::domain::checks::declarations::top_level_types;
use crate::domain::checks::equality::array_equals;
use crate::domain::checks::equality::compare_to_zero;
use crate::domain::checks::equality::enum_comparison;
use crate::domain::checks::equality::floating_compare_to;
use crate::domain::checks::equality::hash_code_names;
use crate::domain::checks::exceptions::catch_variables;
use crate::domain::checks::exceptions::exception_flow;
use crate::domain::checks::exceptions::illegal_catch;
use crate::domain::checks::imports::import_counts;
use crate::domain::checks::inheritance::super_calls;
use crate::domain::checks::layout::array_commas;
use crate::domain::checks::layout::enum_commas;
use crate::domain::checks::metrics::anonymous_lines;
use crate::domain::checks::modifiers::protected_in_final;
use crate::domain::checks::nullness::null_assignment;
use crate::domain::checks::numbers::byte_add;
use crate::domain::checks::numbers::conditional_promotion;
use crate::domain::checks::resources::close_in_finally;
use crate::domain::checks::security::cookies;
use crate::domain::checks::serialization::transient_fields;
use crate::domain::checks::strings::log_guards;
use crate::domain::checks::strings::regex_literals;
use crate::domain::checks::strings::string_instantiation;
use crate::domain::checks::strings::string_range;
use crate::domain::checks::tests::test_bodies;
use crate::domain::checks::calls::call_facts;
use crate::domain::checks::calls::call_match::{CallContext, Criteria, Exempt, finder, need};


use crate::domain::checks::strings::concatenation_in_append;
use crate::domain::checks::shapes::descendant_count::{CountedKinds, DescendantCountCheck};
use crate::domain::checks::equality::identity::{
    equality_need, reference_equality, synchronized_need, synchronized_on_type,
};
use crate::domain::checks::imports::import_declarations::{self, IllegalImports};
use crate::domain::checks::inheritance::inherited;
use crate::domain::checks::metrics::limits;

use crate::domain::checks::names::listed_names::{self, IllegalThrows};
use crate::domain::checks::expressions::operands::{self, Range};




use crate::domain::checks::finder_checks::{Find, FindBoxed, FindCheck};
use crate::domain::checks::finder_checks::{TypedCheck, TypedFind, TypedHitCheck};

use crate::domain::checks::{switches::enum_switch, calls::typed_scope};
use crate::domain::checks::{imports::nested_static_import, nullness::optional_map, inheritance::useless_override};
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::FactNeed;

fn pattern(body: &RuleBody, key: &str) -> Result<JavaRegex, BodyError> {
    let text = body.string_or(key, "")?;
    JavaRegex::new(&text).map_err(|error| BodyError::Invalid(format!("{key}: {}", error.reason())))
}

fn exempt(body: &RuleBody) -> Result<Exempt, BodyError> {
    let name = body.string_or("exempt", "")?;
    Exempt::named(&name).ok_or_else(|| BodyError::Invalid(format!("exempt: unknown shape '{name}'")))
}

pub(super) fn call_finder(body: &RuleBody) -> Result<TypedFind, BodyError> {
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

fn call_match(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let need = exempt(body)?.extend(need());
    let check = TypedCheck::new(body.required("message")?, need, call_finder(body)?);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

/// The typed checks, by name.
pub(crate) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from_iter(
        misc_checks()
            .into_iter()
            .chain(scope_checks())
            .chain(operand_checks())
            .chain(syntax_checks())
            .chain([
                ("call-match".to_owned(), CheckFactory::new(call_match)),
                ("call-facts".to_owned(), CheckFactory::new(call_facts)),
                (
                    "concatenation-in-append".to_owned(),
                    CheckFactory::new(concatenation),
                ),
                (
                    "invalid-regex-literal".to_owned(),
                    simple(
                        regex_literals::invalid_regex_need,
                        regex_literals::invalid_regex_literal,
                    ),
                ),
                (
                    "delegating-override".to_owned(),
                    simple(useless_override::need, useless_override::delegating_override),
                ),
                (
                    "nested-type-static-import".to_owned(),
                    simple(
                        nested_static_import::need,
                        nested_static_import::nested_type_static_import,
                    ),
                ),
                (
                    "mapped-to-optional".to_owned(),
                    simple(optional_map::need, optional_map::mapped_to_optional),
                ),
                (
                    "synchronized-on-type".to_owned(),
                    identity(synchronized_need, synchronized_on_type),
                ),
                (
                    "reference-equality".to_owned(),
                    identity(equality_need, reference_equality),
                ),
                (
                    "descendant-count".to_owned(),
                    CheckFactory::new(descendant_count),
                ),
            ]),
    )
}

fn concatenation(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = concatenation_in_append::concatenation_in_append(
        body.strings("declaring-types")?,
        body.strings("names")?,
    );
    let check = TypedCheck::new(
        body.required("message")?,
        concatenation_in_append::need(),
        find,
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn descendant_count(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = DescendantCountCheck {
        kinds: body.strings("kinds")?,
        counted: CountedKinds {
            kinds: body.strings("counted")?,
            requires_sibling: body.string_map("requires-sibling")?,
            cancelled_by: body.string_map("cancelled-by")?,
            except_first_child: body.string_map("except-first-child")?,
        },
        base: body.integer_or("base", 0)?,
        max: body.integer("max")?,
        exempt_modifiers: body.optional_strings("exempt-modifiers")?,
        message: body.required("message")?,
    };
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn identity(need: fn() -> FactNeed, find: fn(BTreeSet<String>) -> TypedFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = TypedCheck::new(
            body.required("message")?,
            need(),
            find(body.strings("types")?),
        );
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

fn simple(need: fn() -> FactNeed, find: fn() -> TypedFind) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = TypedCheck::new(body.required("message")?, need(), find());
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

fn array_receiver_call(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = array_calls::array_receiver_call(body.required("method")?, body.integer("arguments")?);
    let check = TypedCheck::new(body.required("message")?, array_calls::array_receiver_need(), find);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn unsecured_cookie(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = cookies::unsecured_cookie(body.strings("declaring-types")?);
    let check = TypedCheck::new(body.required("message")?, cookies::cookie_need(), find);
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

fn extends_auto_value(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        auto_value_subclasses::auto_value_need(),
        auto_value_subclasses::extends_auto_value(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn cast_types(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = listed_casts::cast_types(
        body.strings("from")?.into_iter().collect(),
        body.strings("to")?.into_iter().collect(),
    );
    let check = TypedCheck::new(body.required("message")?, listed_casts::cast_need(), find);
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

fn for_override(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        dropped_result_set::calls_need(),
        super_calls::for_override(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn format_string(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = crate::domain::checks::strings::format_string::format_string(
        body.strings("declaring-types")?.into_iter().collect(),
        body.strings("names")?.into_iter().collect(),
    );
    let check = TypedHitCheck::new(
        body.required("message")?,
        crate::domain::checks::strings::format_string::need(),
        find,
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn for_loop_can_be_foreach(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = crate::domain::checks::control_flow::foreach::ForeachCheck::new(body.required("message")?);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn array_equals(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mismatch = body.required("mismatch")?;
    let arrays_vs_other = match mismatch.as_str() {
        "array-and-non-array" => true,
        "incompatible-arrays" => false,
        other => {
            return Err(BodyError::Invalid(format!(
                "unknown array-equals mismatch '{other}'"
            )));
        }
    };
    let check = TypedCheck::new(
        body.required("message")?,
        byte_add::byte_need(),
        array_equals::array_equals(arrays_vs_other),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn call_super(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let position = body.required("position")?;
    let first = match position.as_str() {
        "first" => true,
        "last" => false,
        other => {
            return Err(BodyError::Invalid(format!(
                "unknown call-super position '{other}'"
            )));
        }
    };
    let find = crate::domain::checks::classes::lifecycle::call_super(
        first,
        body.strings("methods")?,
        body.strings("ancestors")?,
    );
    let check = TypedHitCheck::new(
        body.required("message")?,
        crate::domain::checks::classes::lifecycle::call_super_need(),
        find,
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn inherited_member(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let name = body.required("mode")?;
    let mode = inherited::Mode::named(&name)
        .ok_or_else(|| BodyError::Invalid(format!("unknown inherited-member mode '{name}'")))?;
    let check = TypedCheck::new(
        body.required("message")?,
        inherited::need(),
        inherited::inherited_member(mode),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn misc_checks() -> Vec<(String, CheckFactory)> {
    let mut all = first_misc_checks();
    all.extend(second_misc_checks());
    all
}

fn first_misc_checks() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "array-receiver-call".to_owned(),
            CheckFactory::new(array_receiver_call),
        ),
        (
            "unsecured-cookie".to_owned(),
            CheckFactory::new(unsecured_cookie),
        ),
        (
            "compare-to-zero".to_owned(),
            simple(compare_to_zero::compare_need, compare_to_zero::compare_to_zero),
        ),
        (
            "string-instantiation".to_owned(),
            simple(string_instantiation::string_need, string_instantiation::string_instantiation),
        ),
        (
            "unnecessary-varargs-array".to_owned(),
            simple(varargs_arrays::varargs_need, varargs_arrays::unnecessary_varargs_array),
        ),
        (
            "must-invoke-super".to_owned(),
            simple(super_calls::super_need, super_calls::must_invoke_super),
        ),
        ("for-override".to_owned(), CheckFactory::new(for_override)),
        ("jdk8-api".to_owned(), CheckFactory::new(jdk8_api)),
        ("cast-types".to_owned(), CheckFactory::new(cast_types)),
        (
            "use-correct-exception-logging".to_owned(),
            simple(
                exception_flow::logging_need,
                exception_flow::use_correct_exception_logging,
            ),
        ),
    ]
}

fn second_misc_checks() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "extends-auto-value".to_owned(),
            CheckFactory::new(extends_auto_value),
        ),
        (
            "static-qualified-using-expression".to_owned(),
            CheckFactory::new(static_qualified),
        ),
        (
            "close-in-finally".to_owned(),
            simple(close_in_finally::close_need, close_in_finally::close_in_finally),
        ),
        (
            "for-loop-can-be-foreach".to_owned(),
            CheckFactory::new(for_loop_can_be_foreach),
        ),
        (
            "string-range".to_owned(),
            simple(string_range::string_range_need, string_range::string_range),
        ),
        (
            "time-from-int".to_owned(),
            simple(byte_add::byte_need, time_from_int::time_from_int),
        ),
        (
            "floating-compare-to".to_owned(),
            simple(byte_add::byte_need, floating_compare_to::floating_compare_to),
        ),
        ("array-equals".to_owned(), CheckFactory::new(array_equals)),
        (
            "compile-time-constant".to_owned(),
            simple(compile_time_constant::constant_need, compile_time_constant::compile_time_constant),
        ),
        (
            "conditional-promotion".to_owned(),
            simple(byte_add::byte_need, conditional_promotion::conditional_promotion),
        ),
        (
            "byte-add".to_owned(),
            simple(byte_add::byte_need, byte_add::byte_add),
        ),
        (
            "redundant-instanceof".to_owned(),
            simple(redundant_instanceof::instanceof_need, redundant_instanceof::redundant_instanceof),
        ),
        ("call-super".to_owned(), CheckFactory::new(call_super)),
        (
            "inherited-member".to_owned(),
            CheckFactory::new(inherited_member),
        ),
        (
            "inferred-ignored-result".to_owned(),
            simple(inherited::ignored_need, inherited::inferred_ignored_result),
        ),
        ("format-string".to_owned(), CheckFactory::new(format_string)),
        (
            "check-result-set".to_owned(),
            simple(dropped_result_set::calls_need, dropped_result_set::check_result_set),
        ),
        (
            "enum-comparison".to_owned(),
            simple(enum_comparison::calls_and_shapes_need, enum_comparison::enum_comparison),
        ),
        (
            "use-enum-collections".to_owned(),
            simple(enum_collections::shapes_need, enum_collections::use_enum_collections),
        ),
        (
            "guard-log-statement".to_owned(),
            simple(dropped_result_set::calls_need, log_guards::guard_log_statement),
        ),
    ]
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

fn scope_checks() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "repeated-call-argument".to_owned(),
            CheckFactory::new(repeated_call_argument),
        ),
        (
            "method-outside-scope".to_owned(),
            CheckFactory::new(method_outside_scope),
        ),
        (
            "exhaustive-switch-has-default".to_owned(),
            simple(enum_switch::need, enum_switch::exhaustive_has_default),
        ),
        (
            "removable-enum-default".to_owned(),
            simple(enum_switch::need, enum_switch::removable_default),
        ),
        (
            "non-exhaustive-switch".to_owned(),
            simple(enum_switch::need, enum_switch::non_exhaustive),
        ),
    ]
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

fn optional_pattern(body: &RuleBody, key: &str) -> Result<Option<JavaRegex>, BodyError> {
    body.string(key)?
        .map(|text| {
            JavaRegex::new(&text)
                .map_err(|error| BodyError::Invalid(format!("{key}: {}", error.reason())))
        })
        .transpose()
}

fn bound(body: &RuleBody, key: &str) -> Result<Option<i128>, BodyError> {
    body.string(key)?
        .map(|text| {
            text.parse()
                .map_err(|_| BodyError::Invalid(format!("{key} is not a number")))
        })
        .transpose()
}

fn binary_operand_type(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let shared = Range {
        min: bound(body, "literal-min")?,
        max: bound(body, "literal-max")?,
    };
    let mut ranges: BTreeMap<String, Range> = body
        .optional_strings("types")?
        .into_iter()
        .map(|name| (name, shared))
        .collect();
    for entry in body.optional_strings("type-ranges")? {
        let parts: Vec<&str> = entry.split(':').collect();
        let [name, min, max] = parts[..] else {
            return Err(BodyError::Invalid(
                "type-ranges entries are type:min:max".to_owned(),
            ));
        };
        let number = |text: &str| {
            text.parse::<i128>()
                .map_err(|_| BodyError::Invalid("type-ranges holds a bad number".to_owned()))
        };
        ranges.insert(
            name.to_owned(),
            Range {
                min: Some(number(min)?),
                max: Some(number(max)?),
            },
        );
    }
    let find = operands::binary_operand_type(operands::BinaryRule {
        operators: body.strings("operators")?,
        types: ranges,
        both: body.boolean_or("both", false)?,
        either_operand: body.boolean_or("either-operand", false)?,
        skips: operands::Skips {
            non_negative_constants: body.boolean_or("skip-nonnegative-constants", false)?,
            narrowing_cast: body.boolean_or("skip-narrowing-cast", false)?,
        },
    });
    let check = TypedCheck::new(body.required("message")?, operands::binary_need(), find);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn typed_call(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let method = JavaRegex::new(&body.required("method")?)
        .map_err(|error| BodyError::Invalid(error.reason().to_owned()))?;
    let receiver = operands::Receiver {
        text: optional_pattern(body, "receiver-text")?,
        type_name: optional_pattern(body, "receiver-type")?,
    };
    let argument = operands::Argument {
        index: body.integer_or("argument", 0)?,
        types: body.optional_strings("argument-types")?,
        text: optional_pattern(body, "argument-text")?,
    };
    let check = TypedCheck::new(
        body.required("message")?,
        operands::type_need(),
        operands::typed_call(method, receiver, argument),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn call_arguments(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let criteria = operands::CallCriteria {
        declaring_types: body.optional_strings("declaring-types")?,
        names: body.optional_strings("names")?,
        argument_types: body.optional_strings("argument-types")?,
        odd_arguments: body.boolean_or("odd-arguments", false)?,
        null_varargs: body.boolean_or("null-varargs", false)?,
        null_to_non_null: body.boolean_or("null-to-non-null", false)?,
        vararg_element_types: body.optional_strings("vararg-element-types")?,
    };
    let check = TypedCheck::new(
        body.required("message")?,
        operands::arguments_need(),
        operands::call_arguments_check(criteria),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn operand_checks() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "binary-operand-type".to_owned(),
            CheckFactory::new(binary_operand_type),
        ),
        ("typed-call".to_owned(), CheckFactory::new(typed_call)),
        (
            "call-arguments".to_owned(),
            CheckFactory::new(call_arguments),
        ),
    ]
}

fn message_only(find: Find) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = FindCheck::new(body.required("message")?, Box::new(find));
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

pub(super) fn with_limit(key: &'static str, build: fn(usize) -> FindBoxed) -> CheckFactory {
    stating_limit(key, build, |limit| limit)
}

/// `with_limit`, with `{max}` in the message standing for what `stated` makes of the limit.
fn stating_limit(
    key: &'static str,
    build: fn(usize) -> FindBoxed,
    stated: fn(usize) -> usize,
) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let max = body.integer(key)?;
        let message = body.required("message")?.replace("{max}", &stated(max).to_string());
        Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
            message,
            build(max),
        ))))
    })
}

fn syntax_checks() -> Vec<(String, CheckFactory)> {
    let table: [(&str, Find); 11] = [
        ("package-info-types", top_level_types::PACKAGE_INFO_TYPES),
        ("one-top-level-class", top_level_types::ONE_TOP_LEVEL_CLASS),
        ("unit-test-without-assert", test_bodies::UNIT_TEST_WITHOUT_ASSERT),
        ("control-flow-in-test", test_bodies::CONTROL_FLOW_IN_TEST),
        ("no-enum-trailing-comma", enum_commas::NO_ENUM_TRAILING_COMMA),
        (
            "sealed-should-have-permits-list",
            top_level_types::SEALED_SHOULD_HAVE_PERMITS_LIST,
        ),
        (
            "avoid-reassigning-catch-variables",
            catch_variables::AVOID_REASSIGNING_CATCH_VARIABLES,
        ),
        (
            "suspicious-hashcode-name",
            hash_code_names::SUSPICIOUS_HASH_CODE_NAME,
        ),
        ("single-method-singleton", singletons::SINGLE_METHOD_SINGLETON),
        (
            "unnecessary-warning-suppression",
            warning_suppressions::UNNECESSARY_WARNING_SUPPRESSION,
        ),
        ("protected-in-final", protected_in_final::PROTECTED_IN_FINAL),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find)))
        .collect();
    all.push((
        "static-import-count".to_owned(),
        with_limit("max", import_counts::static_import_count_limit),
    ));
    all.push((
        "import-count".to_owned(),
        with_limit("minimum", import_counts::import_count),
    ));
    all.push((
        "unit-test-assert-count".to_owned(),
        with_limit("max", test_bodies::unit_test_assert_count),
    ));
    all.extend(shape_checks());
    all.extend(limit_checks());
    all.extend(name_checks());
    all.extend(super::typed_declared::checks());
    all.extend(super::statements::checks());
    all
}

/// A check name and the finder that takes no parameters.
pub(super) type Plain = (&'static str, fn() -> FindBoxed);

/// A check whose finder decides from a name as written, so it reports with low certainty.
fn low(build: fn() -> FindBoxed) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = FindCheck::new(body.required("message")?, build()).low();
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

/// The checks of a plain table, and those of a table of low-certainty ones.
pub(super) fn plain_and_low(plain_table: &[Plain], low_table: &[Plain]) -> BTreeMap<String, CheckFactory> {
    let mut all: BTreeMap<String, CheckFactory> = plain_table
        .iter()
        .map(|(name, build)| ((*name).to_owned(), plain(*build)))
        .collect();
    all.extend(
        low_table
            .iter()
            .map(|(name, build)| ((*name).to_owned(), low(*build))),
    );
    all
}

pub(super) fn plain(build: fn() -> FindBoxed) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let check = FindCheck::new(body.required("message")?, build());
        Ok(BuiltCheck::Unit(Box::new(check)))
    })
}

/// A check name, the body key holding its limit, and the finder built from it.
type Limited = (&'static str, &'static str, fn(usize) -> FindBoxed);

fn limit_checks() -> Vec<(String, CheckFactory)> {
    let limited: [Limited; 5] = [
        ("nested-if", "problem-depth", limits::nested_if),
        ("field-limit", "max", limits::field_limit),
        ("method-limit", "max", limits::method_limit),
        ("public-count", "minimum", limits::public_count),
        ("switch-density", "minimum", limits::switch_density),
    ];
    let mut all: Vec<(String, CheckFactory)> = limited
        .into_iter()
        .map(|(name, key, build)| (name.to_owned(), with_limit(key, build)))
        .collect();
    // The rule reports from `minimum` up, so one less is the largest number it allows.
    all.push((
        "parameter-limit".to_owned(),
        stating_limit("minimum", limits::parameter_limit, |minimum| {
            minimum.saturating_sub(1)
        }),
    ));
    all.push(("utility-class".to_owned(), plain(limits::utility_class)));
    all.push((
        "public-in-non-public".to_owned(),
        plain(limits::public_in_non_public),
    ));
    all.push((
        "no-clone".to_owned(),
        plain(|| limits::object_method("clone", false)),
    ));
    all.push((
        "no-finalizer".to_owned(),
        plain(|| limits::object_method("finalize", false)),
    ));
    all.push((
        "super-clone".to_owned(),
        plain(|| limits::object_method("clone", true)),
    ));
    all.push((
        "super-finalize".to_owned(),
        plain(|| limits::object_method("finalize", true)),
    ));
    all
}

fn shape_checks() -> Vec<(String, CheckFactory)> {
    let table: [(&str, Find); 3] = [
        ("constants-in-interface", interface_constants::CONSTANTS_IN_INTERFACE),
        ("transient-in-plain-class", transient_fields::TRANSIENT_IN_PLAIN_CLASS),
        ("terminate-vm", |root, unit| {
            vm_termination::terminate_vm()(root, unit)
        }),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find)))
        .collect();
    all.push((
        "null-assignment".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let check = FindCheck::new(body.required("message")?, null_assignment::null_assignment());
            Ok(BuiltCheck::Unit(Box::new(check)))
        }),
    ));
    all.push((
        "anonymous-lines".to_owned(),
        with_limit("max", anonymous_lines::anonymous_lines),
    ));
    all.push((
        "array-trailing-comma".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let demand = body.boolean_or("always-demand-trailing-comma", false)?;
            let check = FindCheck::new(
                body.required("message")?,
                array_commas::array_trailing_comma(demand),
            );
            Ok(BuiltCheck::Unit(Box::new(check)))
        }),
    ));
    all.push((
        "illegal-catch".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let check = FindCheck::new(
                body.required("message")?,
                illegal_catch::illegal_catch(body.strings("illegal-classes")?),
            );
            Ok(BuiltCheck::Unit(Box::new(check)))
        }),
    ));
    all
}

const ILLEGAL_TYPES: [&str; 12] = [
    "HashMap",
    "HashSet",
    "LinkedHashMap",
    "LinkedHashSet",
    "TreeMap",
    "TreeSet",
    "java.util.HashMap",
    "java.util.HashSet",
    "java.util.LinkedHashMap",
    "java.util.LinkedHashSet",
    "java.util.TreeMap",
    "java.util.TreeSet",
];

/// A check over a finder; a body with `certainty = "low"` reports every finding with low certainty.
pub(super) fn built(body: &RuleBody, find: FindBoxed) -> Result<BuiltCheck, BodyError> {
    let check = FindCheck::new(body.required("message")?, find);
    let check = match body.string_or("certainty", "high")?.as_str() {
        "high" => check,
        "low" => check.low(),
        other => {
            return Err(BodyError::Invalid(format!(
                "certainty must be high or low, not {other}"
            )));
        }
    };
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn illegal_import(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let config = IllegalImports {
        packages: body.optional_strings("illegal-pkgs")?,
        classes: body.optional_strings("illegal-classes")?,
        regexp: body.boolean_or("regexp", false)?,
    };
    built(
        body,
        import_declarations::illegal_import(config).map_err(BodyError::Invalid)?,
    )
}

fn illegal_type(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mut names = body.optional_strings("illegal-class-names")?;
    let defaults = names.is_empty();
    if defaults {
        names = ILLEGAL_TYPES.into_iter().map(str::to_owned).collect();
    }
    built(body, listed_names::illegal_type(names, defaults))
}

fn illegal_throws(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let config = IllegalThrows {
        classes: body.strings("illegal-classes")?,
        ignored_names: body.strings("ignored-method-names")?,
        ignore_overridden: body.boolean_or("ignore-overridden-methods", true)?,
    };
    built(body, listed_names::illegal_throws(config))
}

fn name_checks() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "static-import".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    import_declarations::static_import(body.optional_strings("excludes")?),
                )
            }),
        ),
        (
            "illegal-import".to_owned(),
            CheckFactory::new(illegal_import),
        ),
        (
            "redundant-import".to_owned(),
            plain(import_declarations::redundant_import),
        ),
        (
            "illegal-instantiation".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    listed_names::illegal_instantiation(body.optional_strings("classes")?),
                )
            }),
        ),
        ("illegal-type".to_owned(), CheckFactory::new(illegal_type)),
        (
            "illegal-throws".to_owned(),
            CheckFactory::new(illegal_throws),
        ),
        (
            "return-count".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let find = listed_names::return_count(body.integer("max")?, body.integer("max-for-void")?);
                built(body, find)
            }),
        ),
    ]
}
