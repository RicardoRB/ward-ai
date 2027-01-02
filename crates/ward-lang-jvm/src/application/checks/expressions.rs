//! The factories of the expressions checks.
use super::factories::{Plain, plain_and_low, typed_finder, with_limit};
use crate::domain::checks::calls::call_match;
use crate::domain::checks::expressions::{
    boolean_chains, comparison_shapes, expression_checks as expr, expression_style, inner_assignments,
    lambda_returns, operand_bugs, operands, qualified_this, value_type_checks as values,
};
use crate::domain::checks::expressions::operands::Range;
use crate::domain::checks::finder_checks::TypedCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

const PLAIN: [Plain; 13] = [
    ("yoda-condition", comparison_shapes::yoda_condition),
    ("boolean-literal-comparison", comparison_shapes::boolean_literal_comparison),
    ("assert-false", comparison_shapes::assert_false),
    ("modified-control-variable", expression_style::modified_control_variable),
    ("operator-precedence", expression_style::operator_precedence),
    ("complex-boolean-constant", expression_style::complex_boolean_constant),
    ("string-concat-to-text-block", expression_style::string_concat_to_text_block),
    ("pattern-matching-instanceof", expression_style::pattern_matching_instanceof),
    ("self-set", expression_style::self_set),
    ("inner-assignment", inner_assignments::inner_assignment),
    ("block-lambda-return", lambda_returns::block_lambda_return),
    ("pattern-variable-assignment", expr::pattern_variable_assignment),
    ("useless-qualified-this", qualified_this::useless_qualified_this),
];

/// Checks that decide from a name as written, so they report with low certainty.
const NAMED: [Plain; 3] = [
    ("hash-code-in-objects-hash", expression_style::hash_code_in_objects_hash),
    ("throw-specific-exceptions", expression_style::throw_specific_exceptions),
    ("catch-fail", expression_style::catch_fail),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_and_low(&PLAIN, &NAMED);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "short-circuit-boolean".to_owned(),
            typed_finder(operand_bugs::operand_need, operand_bugs::short_circuit_boolean),
        ),
        (
            "narrowing-compound-assignment".to_owned(),
            typed_finder(operand_bugs::operand_need, operand_bugs::narrowing_compound_assignment),
        ),
        (
            "lock-not-before-try".to_owned(),
            typed_finder(operand_bugs::lock_need, operand_bugs::lock_not_before_try),
        ),
        ("boolean-operators".to_owned(), with_limit("max", boolean_chains::boolean_operators)),
        ("unsuitable-hash-key".to_owned(), CheckFactory::new(unsuitable_hash_key)),
        ("zero-bit-mask".to_owned(), typed_finder(values::constant_need, values::zero_mask)),
        ("list-remove-ambiguous".to_owned(), typed_finder(values::call_need, values::list_remove_ambiguous)),
        ("explicit-boxing".to_owned(), typed_finder(values::boxing_need, values::explicit_boxing)),
        ("enum-if-chain".to_owned(), typed_finder(values::enum_need, values::enum_if_chain)),
        (
            "redundant-method-reference".to_owned(),
            typed_finder(values::call_need, values::redundant_method_reference),
        ),
        ("default-to-string".to_owned(), typed_finder(values::call_need, values::default_to_string)),
        (
            "compute-if-absent-reference".to_owned(),
            typed_finder(expr::compute_need, expr::compute_if_absent_reference),
        ),
        ("ternary-coercion".to_owned(), typed_finder(expr::type_need, expr::ternary_coercion)),
        ("casted-argument".to_owned(), CheckFactory::new(casted_argument)),
        ("narrowed-read".to_owned(), typed_finder(call_match::need, expr::narrowed_read)),
        ("binary-operand-type".to_owned(), CheckFactory::new(binary_operand_type)),
        ("typed-call".to_owned(), CheckFactory::new(typed_call)),
        ("call-arguments".to_owned(), CheckFactory::new(call_arguments)),
    ])
}

fn unsuitable_hash_key(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        values::hash_key_need(),
        values::unsuitable_hash_key(body.optional_strings("types")?),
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

fn bound(body: &RuleBody, key: &str) -> Result<Option<i128>, BodyError> {
    body.string(key)?
        .map(|text| {
            text.parse()
                .map_err(|_| BodyError::Invalid(format!("{key} is not a number")))
        })
        .transpose()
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

fn optional_pattern(body: &RuleBody, key: &str) -> Result<Option<JavaRegex>, BodyError> {
    body.string(key)?
        .map(|text| {
            JavaRegex::new(&text)
                .map_err(|error| BodyError::Invalid(format!("{key}: {}", error.reason())))
        })
        .transpose()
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
