//! The Java checks that match calls and operand types by the type facts of a file.
use crate::domain::checks::blocks;
use crate::domain::checks::bodies;
use crate::domain::checks::call_facts;
use crate::domain::checks::call_match::{CallContext, Criteria, Exempt, finder, need};
use crate::domain::checks::class_rules;
use crate::domain::checks::classes;
use crate::domain::checks::classes_more;
use crate::domain::checks::declared;
use crate::domain::checks::descendant_count::{CountedKinds, DescendantCountCheck};
use crate::domain::checks::identity::{
    equality_need, reference_equality, synchronized_need, synchronized_on_type,
};
use crate::domain::checks::imports::{self, IllegalImports};
use crate::domain::checks::inherited;
use crate::domain::checks::limits;
use crate::domain::checks::more_small;
use crate::domain::checks::names::{self, IllegalThrows};
use crate::domain::checks::operands::{self, Range};
use crate::domain::checks::quick_checks;
use crate::domain::checks::shape;
use crate::domain::checks::simple as syntax;
use crate::domain::checks::small_syntax;
use crate::domain::checks::structure;
use crate::domain::checks::support::{Find, FindBoxed, FindCheck};
use crate::domain::checks::support::{TypedCheck, TypedFind, TypedHitCheck};
use crate::domain::checks::typed_misc as misc;
use crate::domain::checks::{enum_switch, typed_scope};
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
    match body.string_or("exempt", "")?.as_str() {
        "" => Ok(Exempt::Nothing),
        "filled-allocation" => Ok(Exempt::FilledAllocation),
        other => Err(BodyError::Invalid(format!("exempt: unknown shape '{other}'"))),
    }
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
    let check = TypedCheck::new(body.required("message")?, need(), call_finder(body)?);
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
                    "invalid-regex-literal".to_owned(),
                    simple(
                        classes_more::invalid_regex_need,
                        classes_more::invalid_regex_literal,
                    ),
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
    let find = misc::array_receiver_call(body.required("method")?, body.integer("arguments")?);
    let check = TypedCheck::new(body.required("message")?, misc::array_receiver_need(), find);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn unsecured_cookie(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = misc::unsecured_cookie(body.strings("declaring-types")?);
    let check = TypedCheck::new(body.required("message")?, misc::cookie_need(), find);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn jdk8_api(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let release = body.integer("java-release")?;
    let check = TypedHitCheck::new(
        body.required("message")?,
        quick_checks::jdk8_need(),
        quick_checks::jdk8_api(i64::try_from(release).unwrap_or(i64::MAX)),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn extends_auto_value(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        more_small::auto_value_need(),
        more_small::extends_auto_value(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn cast_types(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = class_rules::cast_types(
        body.strings("from")?.into_iter().collect(),
        body.strings("to")?.into_iter().collect(),
    );
    let check = TypedCheck::new(body.required("message")?, class_rules::cast_need(), find);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn static_qualified(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        small_syntax::static_qualified_need(),
        small_syntax::static_qualified_using_expression(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn for_override(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        misc::calls_need(),
        misc::for_override(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn format_string(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = crate::domain::checks::format_string::format_string(
        body.strings("declaring-types")?.into_iter().collect(),
        body.strings("names")?.into_iter().collect(),
    );
    let check = TypedHitCheck::new(
        body.required("message")?,
        crate::domain::checks::format_string::need(),
        find,
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn for_loop_can_be_foreach(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = crate::domain::checks::foreach::ForeachCheck::new(body.required("message")?);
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
        misc::byte_need(),
        misc::array_equals(arrays_vs_other),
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
    let find = crate::domain::checks::lifecycle::call_super(
        first,
        body.strings("methods")?,
        body.strings("ancestors")?,
    );
    let check = TypedHitCheck::new(
        body.required("message")?,
        crate::domain::checks::lifecycle::call_super_need(),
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
            simple(misc::compare_need, misc::compare_to_zero),
        ),
        (
            "string-instantiation".to_owned(),
            simple(misc::string_need, misc::string_instantiation),
        ),
        (
            "unnecessary-varargs-array".to_owned(),
            simple(misc::varargs_need, misc::unnecessary_varargs_array),
        ),
        (
            "must-invoke-super".to_owned(),
            simple(misc::super_need, misc::must_invoke_super),
        ),
        ("for-override".to_owned(), CheckFactory::new(for_override)),
        ("jdk8-api".to_owned(), CheckFactory::new(jdk8_api)),
        ("cast-types".to_owned(), CheckFactory::new(cast_types)),
        (
            "use-correct-exception-logging".to_owned(),
            simple(
                class_rules::logging_need,
                class_rules::use_correct_exception_logging,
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
            simple(misc::close_need, misc::close_in_finally),
        ),
        (
            "for-loop-can-be-foreach".to_owned(),
            CheckFactory::new(for_loop_can_be_foreach),
        ),
        (
            "string-range".to_owned(),
            simple(misc::string_range_need, misc::string_range),
        ),
        (
            "time-from-int".to_owned(),
            simple(misc::byte_need, misc::time_from_int),
        ),
        (
            "floating-compare-to".to_owned(),
            simple(misc::byte_need, misc::floating_compare_to),
        ),
        ("array-equals".to_owned(), CheckFactory::new(array_equals)),
        (
            "compile-time-constant".to_owned(),
            simple(misc::constant_need, misc::compile_time_constant),
        ),
        (
            "conditional-promotion".to_owned(),
            simple(misc::byte_need, misc::conditional_promotion),
        ),
        (
            "byte-add".to_owned(),
            simple(misc::byte_need, misc::byte_add),
        ),
        (
            "redundant-instanceof".to_owned(),
            simple(misc::instanceof_need, misc::redundant_instanceof),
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
            simple(misc::calls_need, misc::check_result_set),
        ),
        (
            "enum-comparison".to_owned(),
            simple(misc::calls_and_shapes_need, misc::enum_comparison),
        ),
        (
            "use-enum-collections".to_owned(),
            simple(misc::shapes_need, misc::use_enum_collections),
        ),
        (
            "guard-log-statement".to_owned(),
            simple(misc::calls_need, misc::guard_log_statement),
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
    };
    let check = TypedCheck::new(
        body.required("message")?,
        call_facts::need(),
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
    CheckFactory::new(move |body: &RuleBody| {
        let max = body.integer(key)?;
        let message = body.required("message")?.replace("{max}", &max.to_string());
        Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
            message,
            build(max),
        ))))
    })
}

fn syntax_checks() -> Vec<(String, CheckFactory)> {
    let table: [(&str, Find); 11] = [
        ("package-info-types", syntax::PACKAGE_INFO_TYPES),
        ("one-top-level-class", syntax::ONE_TOP_LEVEL_CLASS),
        ("unit-test-without-assert", syntax::UNIT_TEST_WITHOUT_ASSERT),
        ("control-flow-in-test", syntax::CONTROL_FLOW_IN_TEST),
        ("no-enum-trailing-comma", syntax::NO_ENUM_TRAILING_COMMA),
        (
            "sealed-should-have-permits-list",
            syntax::SEALED_SHOULD_HAVE_PERMITS_LIST,
        ),
        (
            "avoid-reassigning-catch-variables",
            syntax::AVOID_REASSIGNING_CATCH_VARIABLES,
        ),
        (
            "suspicious-hashcode-name",
            syntax::SUSPICIOUS_HASH_CODE_NAME,
        ),
        ("single-method-singleton", syntax::SINGLE_METHOD_SINGLETON),
        (
            "unnecessary-warning-suppression",
            syntax::UNNECESSARY_WARNING_SUPPRESSION,
        ),
        ("protected-in-final", syntax::PROTECTED_IN_FINAL),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find)))
        .collect();
    all.push((
        "static-import-count".to_owned(),
        with_limit("max", syntax::static_import_count_limit),
    ));
    all.push((
        "import-count".to_owned(),
        with_limit("minimum", syntax::import_count),
    ));
    all.push((
        "unit-test-assert-count".to_owned(),
        with_limit("max", syntax::unit_test_assert_count),
    ));
    all.extend(shape_checks());
    all.extend(limit_checks());
    all.extend(name_checks());
    all.extend(block_checks());
    all.extend(class_checks());
    all.extend(super::statements::checks());
    all.extend(declared_checks());
    all.extend(structure_checks());
    all.extend(body_checks());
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
    let limited: [Limited; 6] = [
        ("nested-if", "problem-depth", limits::nested_if),
        ("parameter-limit", "minimum", limits::parameter_limit),
        ("field-limit", "max", limits::field_limit),
        ("method-limit", "max", limits::method_limit),
        ("public-count", "minimum", limits::public_count),
        ("switch-density", "minimum", limits::switch_density),
    ];
    let mut all: Vec<(String, CheckFactory)> = limited
        .into_iter()
        .map(|(name, key, build)| (name.to_owned(), with_limit(key, build)))
        .collect();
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
        ("constants-in-interface", shape::CONSTANTS_IN_INTERFACE),
        ("transient-in-plain-class", shape::TRANSIENT_IN_PLAIN_CLASS),
        ("terminate-vm", |root, unit| {
            shape::terminate_vm()(root, unit)
        }),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find)))
        .collect();
    all.push((
        "null-assignment".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let check = FindCheck::new(body.required("message")?, shape::null_assignment());
            Ok(BuiltCheck::Unit(Box::new(check)))
        }),
    ));
    all.push((
        "anonymous-lines".to_owned(),
        with_limit("max", shape::anonymous_lines),
    ));
    all.push((
        "array-trailing-comma".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let demand = body.boolean_or("always-demand-trailing-comma", false)?;
            let check = FindCheck::new(
                body.required("message")?,
                shape::array_trailing_comma(demand),
            );
            Ok(BuiltCheck::Unit(Box::new(check)))
        }),
    ));
    all.push((
        "illegal-catch".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let check = FindCheck::new(
                body.required("message")?,
                shape::illegal_catch(body.strings("illegal-classes")?),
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
        imports::illegal_import(config).map_err(BodyError::Invalid)?,
    )
}

fn illegal_type(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mut names = body.optional_strings("illegal-class-names")?;
    if names.is_empty() {
        names = ILLEGAL_TYPES.into_iter().map(str::to_owned).collect();
    }
    built(body, names::illegal_type(names))
}

fn illegal_throws(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let config = IllegalThrows {
        classes: body.strings("illegal-classes")?,
        ignored_names: body.strings("ignored-method-names")?,
        ignore_overridden: body.boolean_or("ignore-overridden-methods", true)?,
    };
    built(body, names::illegal_throws(config))
}

fn name_checks() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "static-import".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    imports::static_import(body.optional_strings("excludes")?),
                )
            }),
        ),
        (
            "illegal-import".to_owned(),
            CheckFactory::new(illegal_import),
        ),
        (
            "redundant-import".to_owned(),
            plain(imports::redundant_import),
        ),
        (
            "illegal-instantiation".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    names::illegal_instantiation(body.optional_strings("classes")?),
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
                let find = names::return_count(body.integer("max")?, body.integer("max-for-void")?);
                built(body, find)
            }),
        ),
    ]
}

fn pattern_or(body: &RuleBody, key: &str, fallback: &str) -> Result<JavaRegex, BodyError> {
    let source = body.string_or(key, fallback)?;
    JavaRegex::new(&source).map_err(|error| BodyError::Invalid(format!("'{key}': {error}")))
}

fn block_checks() -> Vec<(String, CheckFactory)> {
    vec![
        (
            "need-braces".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    blocks::need_braces(body.boolean_or("allow-empty-loop-body", false)?),
                )
            }),
        ),
        (
            "avoid-nested-blocks".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    blocks::avoid_nested_blocks(body.boolean_or("allow-in-switch-case", false)?),
                )
            }),
        ),
        (
            "empty-block".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let text_allowed = match body.required("option")?.as_str() {
                    "text" => true,
                    "statement" => false,
                    other => {
                        return Err(BodyError::Invalid(format!(
                            "option must be statement or text, not {other}"
                        )));
                    }
                };
                built(body, blocks::empty_block(text_allowed))
            }),
        ),
        (
            "uncommented-empty-body".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(body, blocks::uncommented_empty_body(body.required("owner")?))
            }),
        ),
        (
            "empty-catch-block".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let find = blocks::empty_catch(
                    pattern_or(body, "comment-format", ".*")?,
                    pattern_or(body, "exception-variable-name", "^$")?,
                );
                built(body, find)
            }),
        ),
        (
            "one-statement-per-line".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    blocks::one_statement_per_line(
                        body.boolean_or("treat-try-resources-as-statement", false)?,
                    ),
                )
            }),
        ),
    ]
}

/// A check name and the finder that takes no parameters.
pub(super) type Plain = (&'static str, fn() -> FindBoxed);

fn class_checks() -> Vec<(String, CheckFactory)> {
    let table: [Plain; 11] = [
        (
            "call-super-in-constructor",
            classes::call_super_in_constructor,
        ),
        ("suspicious-equals-name", classes::suspicious_equals_name),
        ("more-than-one-logger", classes::more_than_one_logger),
        (
            "empty-method-in-abstract-class",
            classes::empty_method_in_abstract_class,
        ),
        (
            "inject-on-member-and-constructor",
            classes::inject_on_member_and_constructor,
        ),
        ("misplaced-scope", classes::misplaced_scope),
        (
            "method-returns-internal-array",
            classes::method_returns_internal_array,
        ),
        ("enclosed-runner-tests", classes::enclosed_runner_tests),
        ("iterable-path-parameter", classes::iterable_path_parameter),
        ("covariant-equals", classes::covariant_equals),
        (
            "type-parameter-qualifier",
            classes::type_parameter_qualifier,
        ),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, build)| (name.to_owned(), plain(build)))
        .collect();
    all.push((
        "avoid-module-import".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let max = body.integer_or("max-allowed-module-imports", 0)?;
            built(
                body,
                imports::avoid_module_import(body.optional_strings("excludes")?, max),
            )
        }),
    ));
    all
}

fn declared_checks() -> Vec<(String, CheckFactory)> {
    let table: [Plain; 5] = [
        (
            "non-final-compile-time-constant",
            declared::non_final_compile_time_constant,
        ),
        ("empty-if", declared::empty_if),
        ("thread-safe-fields", declared::thread_safe_fields),
        ("useless-qualified-this", declared::useless_qualified_this),
        ("type-name-mismatch", declared::type_name_mismatch),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, build)| (name.to_owned(), plain(build)))
        .collect();
    all.push((
        "interface-is-type".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            built(
                body,
                declared::interface_is_type(body.boolean_or("allow-marker-interfaces", false)?),
            )
        }),
    ));
    all.push((
        "throws-count".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let max = body.integer("max")?;
            let find =
                declared::throws_count(max, body.boolean_or("ignore-private-methods", false)?);
            let message = body.required("message")?.replace("{max}", &max.to_string());
            Ok(BuiltCheck::Unit(Box::new(FindCheck::new(message, find))))
        }),
    ));
    all
}

fn structure_checks() -> Vec<(String, CheckFactory)> {
    let table: [Plain; 7] = [
        ("unused-label", structure::unused_label),
        ("default-label-not-last", structure::default_label_not_last),
        ("missing-switch-default", structure::missing_switch_default),
        ("inner-type-last", structure::inner_type_last),
        ("fields-at-start", structure::fields_at_start),
        ("final-class", structure::final_class),
        (
            "abstract-class-without-abstract-method",
            structure::abstract_class_without_abstract_method,
        ),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, build)| (name.to_owned(), plain(build)))
        .collect();
    all.push((
        "constructors-declaration-grouping".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let by_arity = body.boolean_or("order-by-increasing-parameter-count", false)?;
            built(body, structure::constructors_declaration_grouping(by_arity))
        }),
    ));
    all.push((
        "mutable-exception".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            let find = structure::mutable_exception(
                pattern_or(body, "format", "^.*Exception$|^.*Error$|^.*Throwable$")?,
                pattern_or(
                    body,
                    "extended-class-name-format",
                    "^.*Exception$|^.*Error$|^.*Throwable$",
                )?,
            );
            built(body, find)
        }),
    ));
    all
}

fn body_checks() -> Vec<(String, CheckFactory)> {
    let table: [Plain; 5] = [
        ("unnecessary-constructor", bodies::unnecessary_constructor),
        ("loop-ends-with-branch", bodies::loop_ends_with_branch),
        ("identical-catch-branches", bodies::identical_catch_branches),
        ("overwritten-parameter", bodies::overwritten_parameter),
        ("parameter-assignment", bodies::parameter_assignment),
    ];
    let mut all: Vec<(String, CheckFactory)> = table
        .into_iter()
        .map(|(name, build)| (name.to_owned(), plain(build)))
        .collect();
    all.push((
        "hide-utility-class-constructor".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            built(
                body,
                bodies::hide_utility_class_constructor(
                    body.optional_strings("ignore-annotated-by")?,
                ),
            )
        }),
    ));
    all.push((
        "explicit-initialization".to_owned(),
        CheckFactory::new(|body: &RuleBody| {
            built(
                body,
                bodies::explicit_initialization(body.boolean_or("only-object-references", false)?),
            )
        }),
    ));
    all
}
