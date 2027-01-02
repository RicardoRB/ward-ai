//! The factories of the declarations checks.
use super::factories::{Plain, built, message_only, pattern_or, plain_table};
use crate::domain::checks::declarations::{
    array_dimensions, declaration_bugs, declaration_rules as rules, early_declarations, local_order,
    main_methods, overload_order, parameter_shapes, parameter_writes, parameters, path_parameters, structure,
    top_level_types, var_declarations,
};
use crate::domain::checks::declarations::declaration_facts::Declared;
use crate::domain::checks::finder_checks::{Find, TypedCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 42] = [
    ("mixed-array-dimensions", array_dimensions::mixed_array_dimensions),
    ("default-package", array_dimensions::default_package),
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
    ("var-with-primitive", var_declarations::var_with_primitive),
    ("return-from-void", rules::return_from_void),
    ("suppress-warnings-without-explanation", rules::suppress_warnings_without_explanation),
    ("type-name-shadowing", rules::type_name_shadowing),
    ("lock-on-non-enclosing-class-literal", rules::lock_on_non_enclosing_class_literal),
    ("finally-break-continue", rules::finally_jump),
    ("inline-format-string", rules::inline_format_string),
    ("array-last-parameter", parameter_shapes::array_last_parameter),
    ("assert-on-parameter", parameter_shapes::assert_on_parameter),
    ("final-parameters", parameters::final_parameters),
    ("premature-declaration", early_declarations::premature_declaration),
    ("local-declaration-order", local_order::local_declaration_order),
    ("final-local-variable", parameters::final_local_variable),
    ("unnecessary-parentheses", parameters::unnecessary_parentheses),
    ("main-method", main_methods::main_method),
    ("iterable-path-parameter", path_parameters::iterable_path_parameter),
    ("unused-label", structure::unused_label),
    ("default-label-not-last", structure::default_label_not_last),
    ("missing-switch-default", structure::missing_switch_default),
    ("inner-type-last", structure::inner_type_last),
    ("fields-at-start", structure::fields_at_start),
    ("final-class", structure::final_class),
    ("abstract-class-without-abstract-method", structure::abstract_class_without_abstract_method),
    ("overwritten-parameter", parameter_writes::overwritten_parameter),
    ("parameter-assignment", parameter_writes::parameter_assignment),
];

const FINDS: [(&str, Find); 3] = [
    ("package-info-types", top_level_types::PACKAGE_INFO_TYPES),
    ("one-top-level-class", top_level_types::ONE_TOP_LEVEL_CLASS),
    ("sealed-should-have-permits-list", top_level_types::SEALED_SHOULD_HAVE_PERMITS_LIST),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(FINDS
        .into_iter()
        .map(|(name, find)| (name.to_owned(), message_only(find))));
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "incorrect-main-method".to_owned(),
            CheckFactory::new(|body: &RuleBody| built(body, rules::incorrect_main_method(body.integer("java-release")?))),
        ),
        ("declaration-facts".to_owned(), CheckFactory::new(declaration_facts)),
        (
            "unused-formal-parameter".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    parameters::unused_formal_parameter(body.boolean_or("check-all", false)?),
                )
            }),
        ),
        (
            "method-count".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let limits = parameters::MethodLimits {
                    total: body.integer("max-total")?,
                    private: body.integer("max-private")?,
                    package: body.integer("max-package")?,
                    protected: body.integer("max-protected")?,
                    public: body.integer("max-public")?,
                };
                built(body, parameters::method_count(limits))
            }),
        ),
        (
            "overload-methods-declaration-order".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let order = if body.boolean_or("order-by-increasing-parameter-count", false)? {
                    overload_order::OverloadOrder::ByArity
                } else {
                    overload_order::OverloadOrder::Grouped
                };
                built(body, overload_order::overload_methods_declaration_order(order))
            }),
        ),
        (
            "constructors-declaration-grouping".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let by_arity = body.boolean_or("order-by-increasing-parameter-count", false)?;
                built(body, structure::constructors_declaration_grouping(by_arity))
            }),
        ),
        (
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
        ),
    ])
}

fn declaration_facts(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let declared = Declared::named(&body.required("test")?)
        .ok_or_else(|| BodyError::Invalid("unknown declaration test".to_owned()))?;
    let check = TypedCheck::new(
        body.required("message")?,
        declared.need(),
        declared.finder(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}
