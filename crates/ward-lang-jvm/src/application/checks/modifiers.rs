//! The factories of the modifier and annotation placement checks.
use super::typed::{built, plain};
use crate::domain::checks::annotations::annotation_checks as annotations;
use crate::domain::checks::modifiers::implied_modifiers::{
    ImpliedStatic, InterfaceFlags, class_member_implied_modifier, interface_member_implied_modifier,
    record_accessor_override,
};
use crate::domain::checks::modifiers::modifier_style::{StyleOptions, annotation_use_style};
use crate::domain::checks::modifiers::compact_modifiers;
use crate::domain::checks::modifiers::modifier_placement;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "modifier-order".to_owned(),
            plain(modifier_placement::modifier_order),
        ),
        (
            "redundant-modifier".to_owned(),
            plain(modifier_placement::redundant_modifier),
        ),
        (
            "redundant-modifier-compact-source".to_owned(),
            plain(compact_modifiers::redundant_modifier_compact_source),
        ),
        (
            "openjdk-annotation-location".to_owned(),
            plain(modifier_placement::openjdk_annotation_location),
        ),
        (
            "annotation-location".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    modifier_placement::annotation_location(
                        body.boolean_or("allow-sameline-single-parameterless-annotation", true)?,
                        body.boolean_or("allow-sameline-parameterized-annotation", false)?,
                    ),
                )
            }),
        ),
        (
            "annotation-use-style".to_owned(),
            CheckFactory::new(annotation_style),
        ),
        (
            "annotation-on-same-line".to_owned(),
            plain(annotations::annotation_on_same_line),
        ),
        (
            "package-annotation".to_owned(),
            plain(annotations::package_annotation),
        ),
        (
            "missing-override-on-record-accessor".to_owned(),
            plain(record_accessor_override),
        ),
        (
            "suppress-warnings".to_owned(),
            CheckFactory::new(suppress_warnings),
        ),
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
        (
            "missing-override".to_owned(),
            javadoc_annotation_factory(true),
        ),
        (
            "missing-deprecated".to_owned(),
            javadoc_annotation_factory(false),
        ),
        (
            "class-member-implied-modifier".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    class_member_implied_modifier(ImpliedStatic {
                        enum_flag: body.boolean_or("violate-implied-static-on-nested-enum", true)?,
                        interface_flag: body
                            .boolean_or("violate-implied-static-on-nested-interface", true)?,
                        record_flag: body
                            .boolean_or("violate-implied-static-on-nested-record", true)?,
                    }),
                )
            }),
        ),
        (
            "interface-member-implied-modifier".to_owned(),
            CheckFactory::new(interface_member),
        ),
    ])
}

const INTERFACE_OPTIONS: [(&str, &str); 7] = [
    ("violate-implied-abstract-method", "abstract-method"),
    ("violate-implied-final-field", "final-field"),
    ("violate-implied-public-field", "public-field"),
    ("violate-implied-public-method", "public-method"),
    ("violate-implied-public-nested", "public-nested"),
    ("violate-implied-static-field", "static-field"),
    ("violate-implied-static-nested", "static-nested"),
];

fn interface_member(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mut on = BTreeSet::new();
    for (key, name) in INTERFACE_OPTIONS {
        if body.boolean_or(key, true)? {
            on.insert(name);
        }
    }
    built(body, interface_member_implied_modifier(InterfaceFlags(on)))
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

fn annotation_style(
    body: &RuleBody,
) -> Result<ward_analysis_engine::application::rule::BuiltCheck, BodyError> {
    let options = StyleOptions {
        closing_parens: body.required("closing-parens")?,
        element_style: body.required("element-style")?,
        trailing_array_comma: body.required("trailing-array-comma")?,
    }
    .validated()
    .map_err(BodyError::Invalid)?;
    built(body, annotation_use_style(options))
}
