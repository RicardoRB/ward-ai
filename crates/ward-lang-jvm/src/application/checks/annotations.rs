//! The factories of the annotations checks.
use super::factories::{Plain, built, compiled, message_only, plain_table, unset_pattern};
use crate::domain::checks::annotations::{
    annotation_bugs, annotation_checks as annotations, annotation_structure, assisted_parameters,
    auto_value_subclasses, injection, injection_scopes, inline_me, qualifier_count, reflection_queries,
    reflective_lookups, warning_suppressions,
};
use crate::domain::checks::annotations::annotated_member::{Criteria, annotated_member};
use crate::domain::checks::annotations::annotation_structure::Criteria as AnnotationCriteria;
use crate::domain::checks::finder_checks::{Find, TypedHitCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

const PLAIN: [Plain; 22] = [
    ("nullable-primitive", annotation_bugs::nullable_primitive),
    ("nullable-void", annotation_bugs::nullable_void),
    ("nullable-optional", annotation_bugs::nullable_optional),
    ("multiple-nullness-annotations", annotation_bugs::multiple_nullness_annotations),
    ("assisted-inject-and-inject-on-constructor", annotation_bugs::assisted_inject_and_inject_on_constructor),
    ("inject-on-abstract-class-constructor", annotation_bugs::inject_on_abstract_class_constructor),
    ("scope-on-interface-or-abstract-class", annotation_bugs::scope_on_interface_or_abstract_class),
    ("test-method-prefix", annotation_bugs::test_method_prefix),
    ("single-value-test-parameter", annotation_bugs::single_value_test_parameter),
    ("javax-inject-on-final-field", injection::javax_inject_on_final_field),
    ("assisted-inject-and-inject", injection::assisted_inject_and_inject),
    ("use-binds", injection::use_binds),
    ("mutable-guice-module", injection::mutable_guice_module),
    ("annotation-on-same-line", annotations::annotation_on_same_line),
    ("package-annotation", annotations::package_annotation),
    ("inline-me", inline_me::inline_me),
    ("qualifier-count", qualifier_count::qualifier_count),
    ("non-runtime-annotation-lookup", reflective_lookups::non_runtime_annotation_lookup),
    ("assisted-parameters", assisted_parameters::assisted_parameters),
    ("annotation-reflection", reflection_queries::annotation_reflection),
    ("inject-on-member-and-constructor", injection_scopes::inject_on_member_and_constructor),
    ("misplaced-scope", injection_scopes::misplaced_scope),
];

const FINDS: [(&str, Find); 1] = [
    ("unnecessary-warning-suppression", warning_suppressions::UNNECESSARY_WARNING_SUPPRESSION),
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
        ("annotation-structure".to_owned(), CheckFactory::new(annotation_structure)),
        ("annotated-member".to_owned(), CheckFactory::new(annotated)),
        ("suppress-warnings".to_owned(), CheckFactory::new(suppress_warnings)),
        (
            "annotated-declaration-visibility".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    annotations::annotated_declaration_visibility(
                        body.strings("annotations")?,
                        body.strings("visibility")?,
                    ),
                )
            }),
        ),
        ("missing-override".to_owned(), javadoc_annotation_factory(true)),
        ("missing-deprecated".to_owned(), javadoc_annotation_factory(false)),
        ("extends-auto-value".to_owned(), CheckFactory::new(extends_auto_value)),
    ])
}

fn annotation_structure(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let class_has = body
        .optional_strings("class-has")?
        .iter()
        .map(|source| compiled("class-has", source))
        .collect::<Result<Vec<_>, _>>()?;
    let most = if body.contains("most") {
        Some(body.integer("most")?)
    } else {
        None
    };
    let criteria = AnnotationCriteria {
        types: body.optional_strings("types")?.into_iter().collect(),
        class_has,
        class_lacks: unset_pattern(body, "class-lacks")?,
        enclosing: body.boolean_or("enclosing", false)?,
        inherited: body.boolean_or("inherited", false)?,
        members: unset_pattern(body, "members")?,
        member_kind: body.string_or("member-kind", "")?,
        least: body.integer_or("least", 0)?,
        most,
        report_members: body.boolean_or("report-members", false)?,
    };
    built(body, annotation_structure::annotation_structure(criteria))
}

fn annotated(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let text = body
        .string("text")?
        .map(|source| {
            JavaRegex::new(&source)
                .map_err(|error| BodyError::Invalid(format!("text: {}", error.reason())))
        })
        .transpose()?;
    let criteria = Criteria {
        declaration: body.required("declaration")?,
        annotations: body.strings("annotations")?,
        modifiers: body.optional_strings("modifiers")?,
        absent_modifiers: body.optional_strings("absent-modifiers")?,
        absent_annotations: body.optional_strings("absent-annotations")?,
        text,
    };
    built(body, annotated_member(criteria))
}

fn suppress_warnings(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let format = JavaRegex::new(&body.required("format")?)
        .map_err(|error| BodyError::Invalid(format!("format: {}", error.reason())))?;
    built(body, annotations::suppress_warnings(format))
}

fn javadoc_annotation_factory(methods_only_default: bool) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let tag = JavaRegex::new(&annotations::tag_pattern(&body.required("tag")?))
            .map_err(|error| BodyError::Invalid(format!("tag: {}", error.reason())))?;
        let methods_only = body.boolean_or("methods-only", methods_only_default)?;
        built(
            body,
            annotations::javadoc_annotation(tag, body.required("annotation")?, methods_only),
        )
    })
}

fn extends_auto_value(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = TypedHitCheck::new(
        body.required("message")?,
        auto_value_subclasses::auto_value_need(),
        auto_value_subclasses::extends_auto_value(),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}
