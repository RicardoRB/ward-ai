//! The factories of the checks on comparisons, casts, annotations and `this` qualifiers of Java.
use super::typed::{Plain, plain};
use crate::domain::checks::finder_checks::{FindCheck, TypedCheck};
use crate::domain::checks::{annotations::annotation_bugs, bug_shapes};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 23] = [
    ("yoda-condition", bug_shapes::yoda_condition),
    ("boolean-literal-comparison", bug_shapes::boolean_literal_comparison),
    ("negative-char-literal", bug_shapes::negative_char_literal),
    ("int-literal-cast", bug_shapes::int_literal_cast),
    ("assert-false", bug_shapes::assert_false),
    ("mixed-array-dimensions", bug_shapes::mixed_array_dimensions),
    ("named-like-contextual-keyword", bug_shapes::named_like_contextual_keyword),
    ("class-named-like-type-parameter", bug_shapes::class_named_like_type_parameter),
    ("type-parameter-naming", bug_shapes::type_parameter_naming),
    ("variable-name-same-as-type", bug_shapes::variable_name_same_as_type),
    ("type-parameter-shadowing", bug_shapes::type_parameter_shadowing),
    ("default-package", bug_shapes::default_package),
    ("unnecessary-break-in-switch", bug_shapes::unnecessary_break_in_switch),
    ("hard-coded-sd-card-path", bug_shapes::hard_coded_sd_card_path),
    ("math-absolute-negative", bug_shapes::math_absolute_negative),
    ("nullable-primitive", annotation_bugs::nullable_primitive),
    ("nullable-void", annotation_bugs::nullable_void),
    ("nullable-optional", annotation_bugs::nullable_optional),
    ("multiple-nullness-annotations", annotation_bugs::multiple_nullness_annotations),
    ("assisted-inject-and-inject-on-constructor", annotation_bugs::assisted_inject_and_inject_on_constructor),
    ("inject-on-abstract-class-constructor", annotation_bugs::inject_on_abstract_class_constructor),
    ("scope-on-interface-or-abstract-class", annotation_bugs::scope_on_interface_or_abstract_class),
    ("test-method-prefix", annotation_bugs::test_method_prefix),
];

fn modify_collection_in_loop(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedCheck::new(
        body.required("message")?,
        bug_shapes::modification_need(),
        bug_shapes::modify_collection_in_loop(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn redundant_this(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let options = bug_shapes::RedundantThisOptions {
        check_methods: body.boolean_or("check-methods", false)?,
        allow_adjacent_to_required_this: body.boolean_or("allow-adjacent-to-required-this", true)?,
    };
    let check = FindCheck::new(body.required("message")?, bug_shapes::redundant_this(options));
    Ok(BuiltCheck::Unit(Box::new(check)))
}

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all: BTreeMap<String, CheckFactory> =
        PLAIN.into_iter().map(|(name, build)| (name.to_owned(), plain(build))).collect();
    all.insert(
        "single-value-test-parameter".to_owned(),
        plain(annotation_bugs::single_value_test_parameter),
    );
    all.insert("redundant-this".to_owned(), CheckFactory::new(redundant_this));
    all.insert(
        "modify-collection-in-loop".to_owned(),
        CheckFactory::new(modify_collection_in_loop),
    );
    all
}
