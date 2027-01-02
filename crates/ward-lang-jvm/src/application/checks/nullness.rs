//! The factories of the nullness checks.
use super::factories::{Plain, built, plain_table, typed_finder};
use crate::domain::checks::calls::typed_arguments;
use crate::domain::checks::finder_checks::{FindCheck, Hit, TypedCheck, TypedHitCheck};
use crate::domain::checks::nullness::{
    console_null, known_null, null_assignment, nullness_markers, optional_map, override_nullness,
    qualifier_flow, redundant_null_check, wildcard_checks,
};
use crate::domain::checks::nullness::annotation_rules::{finder, names, need, plain};
use crate::domain::checks::nullness::known_null::Mode as NullMode;
use crate::domain::checks::nullness::null_flow::{NullDataflowCheck, Pattern};
use crate::domain::checks::nullness::override_nullness::Mode;
use crate::domain::checks::nullness::qualifier_flow::TypeQualifierCheck;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 9] = [
    ("nullable-constructor", nullness_markers::nullable_constructor),
    ("nullable-primitive-array", nullness_markers::nullable_primitive_array),
    ("equals-missing-nullable", nullness_markers::equals_missing_nullable),
    ("parameter-missing-nullable", nullness_markers::parameter_missing_nullable),
    ("field-missing-nullable", nullness_markers::field_missing_nullable),
    ("void-missing-nullable", nullness_markers::void_missing_nullable),
    ("returns-null-collection", nullness_markers::returns_null_collection),
    ("system-console-null", console_null::system_console_null),
    ("redundant-null-check", redundant_null_check::redundant_null_check),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all.extend(annotation_checks());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "return-missing-nullable".to_owned(),
            typed_finder(typed_arguments::need, nullness_markers::return_missing_nullable),
        ),
        ("known-null".to_owned(), CheckFactory::new(known_null)),
        ("null-dataflow".to_owned(), CheckFactory::new(null_dataflow)),
        ("type-qualifier".to_owned(), CheckFactory::new(type_qualifier)),
        (
            "unsafe-wildcard".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(FindCheck::new(
                    body.required("message")?,
                    wildcard_checks::unsafe_wildcard(),
                ))))
            }),
        ),
        ("mapped-to-optional".to_owned(), typed_finder(optional_map::need, optional_map::mapped_to_optional)),
        (
            "null-assignment".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let check = FindCheck::new(body.required("message")?, null_assignment::null_assignment());
                Ok(BuiltCheck::Unit(Box::new(check)))
            }),
        ),
    ])
}

fn known_null(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = NullMode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown known-null mode".to_owned()))?;
    built(body, known_null::known_null(mode))
}

fn null_dataflow(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = body.required("mode")?;
    let pattern = Pattern::named(&mode)
        .ok_or_else(|| BodyError::Invalid(format!("'mode': unknown mode {mode}")))?;
    Ok(BuiltCheck::Unit(Box::new(NullDataflowCheck::new(
        pattern,
        body.required("message")?,
    ))))
}

fn type_qualifier(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = body.required("mode")?;
    let pattern = qualifier_flow::Pattern::named(&mode)
        .ok_or_else(|| BodyError::Invalid(format!("'mode': unknown mode {mode}")))?;
    Ok(BuiltCheck::Unit(Box::new(TypeQualifierCheck::new(
        pattern,
        body.required("message")?,
    ))))
}

/// A finder that reads the syntax of a file alone.
type PlainFind = fn(&SyntaxNode) -> Vec<Hit>;

fn annotation_checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_checks();
    all.extend(typed_checks());
    all.insert(
        "override-nullness".to_owned(),
        CheckFactory::new(override_nullness),
    );
    all
}

fn override_nullness(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = body.required("mode")?;
    let mode = Mode::named(&mode)
        .ok_or_else(|| BodyError::Invalid(format!("'mode': unknown mode {mode}")))?;
    let find = override_nullness::finder(mode, body.strings("nullable")?, body.strings("nonnull")?);
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        override_nullness::need(),
        find,
    ))))
}

fn plain_checks() -> BTreeMap<String, CheckFactory> {
    let plain: [(&str, PlainFind); 4] = [
        ("nullable-on-containing-class", plain::nullable_on_containing_class),
        ("nullable-parameter-dereferenced", plain::nullable_parameter_dereferenced),
        ("null-return-dereference", plain::null_return_dereference),
        ("nonnull-field-init", plain::nonnull_field_init),
    ];
    plain
        .into_iter()
        .map(|(name, find)| {
            (
                name.to_owned(),
                CheckFactory::new(move |body: &RuleBody| {
                    built(body, Box::new(move |root, _unit| find(root)))
                }),
            )
        })
        .collect()
}

fn typed_checks() -> BTreeMap<String, CheckFactory> {
    names()
        .into_iter()
        .map(|name| {
            (
                name.to_owned(),
                CheckFactory::new(move |body: &RuleBody| build(name, body)),
            )
        })
        .collect()
}

fn build(name: &str, body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = finder(name)
        .ok_or_else(|| BodyError::Invalid(format!("unknown nullness rule {name}")))?;
    Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
        body.required("message")?,
        need(name),
        find,
    ))))
}
