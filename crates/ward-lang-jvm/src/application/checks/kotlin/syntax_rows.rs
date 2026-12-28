//! Builds the Kotlin checks of the rows that read the syntax tree from their rule bodies. A body
//! names its `message`, and where the rule has them a `max` and a `pattern`.
use crate::domain::checks::kotlin::syntax_rows::{
    self as rows, Find, Options, SyntaxRowCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The finders of this family, by check name.
const FINDERS: [(&str, Find); 46] = [
    ("kotlin-annotation-location", rows::annotation_location),
    ("kotlin-annotation-on-same-line", rows::annotation_on_same_line),
    ("kotlin-array-trailing-comma", rows::array_trailing_comma),
    ("kotlin-braces-on-when-statements", rows::braces_on_when_statements),
    ("kotlin-cascading-call-wrapping", rows::cascading_call_wrapping),
    ("kotlin-class-ordering", rows::class_ordering),
    ("kotlin-complex-interface", rows::complex_interface),
    ("kotlin-custom-import-order", rows::custom_import_order),
    ("kotlin-import-order", rows::import_order),
    ("kotlin-max-chained-calls-on-same-line", rows::max_chained_calls_on_same_line),
    ("kotlin-method-overloading", rows::method_overloading),
    ("kotlin-multiline-lambda-it-parameter", rows::multiline_lambda_it_parameter),
    ("kotlin-replace-safe-call-chain-with-run", rows::replace_safe_call_chain_with_run),
    ("kotlin-unnecessary-fully-qualified-type", rows::unnecessary_fully_qualified_type),
    ("kotlin-use-data-class", rows::use_data_class),
    ("kotlin-abbreviation-name", rows::abbreviation_as_word_in_name),
    ("kotlin-collapsible-if", rows::collapsible_if),
    ("kotlin-covariant-equals", rows::covariant_equals),
    ("kotlin-equals-hash-code", rows::equals_hash_code),
    ("kotlin-modifier-order", rows::modifier_order),
    ("kotlin-mutable-exception", rows::mutable_exception),
    ("kotlin-need-braces", rows::need_braces),
    ("kotlin-nested-for-depth", rows::nested_for_depth),
    ("kotlin-nested-if-depth", rows::nested_if_depth),
    ("kotlin-nested-try-depth", rows::nested_try_depth),
    ("kotlin-no-clone", rows::no_clone),
    ("kotlin-parameter-name", rows::parameter_name),
    ("kotlin-protected-in-final", rows::protected_member_in_final_class),
    ("kotlin-redundant-import", rows::redundant_import),
    ("kotlin-simplify-boolean-expression", rows::simplify_boolean_expression),
    ("kotlin-simplify-boolean-return", rows::simplify_boolean_return),
    ("kotlin-string-literal-equality", rows::string_literal_equality),
    ("kotlin-trailing-comment", rows::trailing_comment),
    ("kotlin-class-fan-out", rows::class_fan_out_complexity),
    ("kotlin-could-be-sequence", rows::could_be_sequence),
    ("kotlin-coupling-between-objects", rows::coupling_between_objects),
    ("kotlin-explicit-element-access", rows::explicit_element_access),
    ("kotlin-dont-downcast-collection-types", rows::dont_downcast_collection_types),
    ("kotlin-forbidden-annotation", rows::forbidden_annotation),
    ("kotlin-forbidden-method-call", rows::forbidden_method_call),
    ("kotlin-n-path", rows::n_path_complexity),
    ("kotlin-named-arguments", rows::named_arguments),
    ("kotlin-property-used-before-declaration", rows::property_used_before_declaration),
    ("kotlin-unnecessary-inner-class", rows::unnecessary_inner_class),
    ("kotlin-return-from-finally", rows::return_from_finally),
    ("kotlin-suspend-fun-swallowed-cancellation", rows::suspend_fun_swallowed_cancellation),
];

fn build(body: &RuleBody, find: Find) -> Result<BuiltCheck, BodyError> {
    let pattern = body
        .string("pattern")?
        .map(|text| {
            JavaRegex::new(&text)
                .map_err(|error| BodyError::Invalid(format!("pattern: {}", error.reason())))
        })
        .transpose()?;
    let options = Options {
        message: body.required("message")?,
        max: body.integer_or("max", 0)?,
        pattern,
        names: body.optional_strings("names")?,
    };
    Ok(BuiltCheck::Unit(Box::new(SyntaxRowCheck::new(options, find))))
}

/// The one row that reads the type facts: which calls construct a class.
fn data_abstraction_coupling(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let max = body.integer_or("max", 0)?;
    let check = rows::class_data_abstraction_coupling(max, body.required("message")?);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

/// The checks of this family, by name.
pub(crate) fn checks() -> BTreeMap<String, CheckFactory> {
    FINDERS
        .iter()
        .map(|&(name, find)| (name.to_owned(), CheckFactory::new(move |body| build(body, find))))
        .chain([("kotlin-class-data-abstraction-coupling".to_owned(), CheckFactory::new(data_abstraction_coupling))])
        .collect()
}
