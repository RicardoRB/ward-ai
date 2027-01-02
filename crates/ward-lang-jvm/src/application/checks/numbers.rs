//! The factories of the numbers checks.
use super::factories::{Plain, built, hit_finder, plain_table, typed_finder};
use crate::domain::checks::finder_checks::{TypedCheck, TypedHitCheck};
use crate::domain::checks::numbers::{
    byte_add, clamps_and_masks, conditional_promotion, int_limit_comparison, integer_arithmetic, literal_bugs,
    literal_casts, literal_values, magic_numbers, numeric_checks as numeric, shift_of_sum, value_range,
};
use crate::domain::checks::numbers::integer_arithmetic::Mode as ArithmeticMode;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 13] = [
    ("negative-char-literal", literal_casts::negative_char_literal),
    ("int-literal-cast", literal_casts::int_literal_cast),
    ("math-absolute-negative", literal_casts::math_absolute_negative),
    ("big-decimal-literal-double", literal_bugs::big_decimal_literal_double),
    ("boxed-primitive-constructor", literal_bugs::boxed_primitive_constructor),
    ("attempted-negative-zero", literal_bugs::attempted_negative_zero),
    ("floating-point-literal-precision", literal_bugs::floating_point_literal_precision),
    ("constant-overflow", numeric::constant_overflow),
    ("value-range-condition", value_range::value_range_condition),
    ("inexact-decimal-argument", literal_values::inexact_decimal_argument),
    ("shift-of-sum", shift_of_sum::shift_of_sum),
    ("constant-clamp", clamps_and_masks::constant_clamp),
    ("bit-mask-comparison", clamps_and_masks::bit_mask_comparison),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("integer-arithmetic".to_owned(), CheckFactory::new(integer_arithmetic)),
        ("int-limit-comparison".to_owned(), CheckFactory::new(int_limit_comparison)),
        ("float-precision".to_owned(), typed_finder(numeric::float_need, numeric::float_precision)),
        ("lossy-primitive-compare".to_owned(), hit_finder(numeric::lossy_need, numeric::lossy_primitive_compare)),
        ("type-range-condition".to_owned(), hit_finder(numeric::range_need, numeric::type_range_condition)),
        ("nonnegative-size-comparison".to_owned(), CheckFactory::new(nonnegative_size)),
        (
            "magic-number".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let mut ignored = Vec::new();
                for number in body.optional_strings("ignore-numbers")? {
                    let parsed = magic_numbers::value(&number)
                        .ok_or_else(|| BodyError::Invalid(format!("'{number}' is not a number")))?;
                    ignored.push(parsed.abs());
                }
                let options = magic_numbers::MagicOptions {
                    ignored,
                    fields: body.boolean_or("ignore-field-declaration", false)?,
                    annotations: body.boolean_or("ignore-annotation", false)?,
                    hash_code: body.boolean_or("ignore-hash-code-method", false)?,
                };
                built(body, magic_numbers::magic_number(options))
            }),
        ),
        (
            "conditional-promotion".to_owned(),
            typed_finder(byte_add::byte_need, conditional_promotion::conditional_promotion),
        ),
        ("byte-add".to_owned(), typed_finder(byte_add::byte_need, byte_add::byte_add)),
    ])
}

fn integer_arithmetic(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = ArithmeticMode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown integer-arithmetic mode".to_owned()))?;
    let check = TypedCheck::new(
        body.required("message")?,
        integer_arithmetic::need(),
        integer_arithmetic::integer_arithmetic(mode),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn int_limit_comparison(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(body, int_limit_comparison::int_limit_comparison())
}

fn nonnegative_size(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let rule = numeric::Sizes {
        types: body.strings("types")?,
        comparisons: body.strings("comparisons")?,
        array_length: body.boolean_or("array-length", false)?,
    };
    Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
        body.required("message")?,
        numeric::size_need(),
        numeric::nonnegative_size_comparison(rule),
    ))))
}
