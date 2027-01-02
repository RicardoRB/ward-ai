//! The factories of the modifiers checks.
use super::factories::{Plain, built, message_only, plain_table};
use crate::domain::checks::finder_checks::Find;
use crate::domain::checks::modifiers::{
    compact_modifiers, compile_time_constants, modifier_placement, pattern_finals, protected_in_final,
    required_modifiers,
};
use crate::domain::checks::modifiers::implied_modifiers::{
    ImpliedStatic, InterfaceFlags, class_member_implied_modifier, interface_member_implied_modifier,
    record_accessor_override,
};
use crate::domain::checks::modifiers::modifier_style::{StyleOptions, annotation_use_style};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const INTERFACE_OPTIONS: [(&str, &str); 7] = [
    ("violate-implied-abstract-method", "abstract-method"),
    ("violate-implied-final-field", "final-field"),
    ("violate-implied-public-field", "public-field"),
    ("violate-implied-public-method", "public-method"),
    ("violate-implied-public-nested", "public-nested"),
    ("violate-implied-static-field", "static-field"),
    ("violate-implied-static-nested", "static-nested"),
];

const PLAIN: [Plain; 8] = [
    ("modifier-order", modifier_placement::modifier_order),
    ("redundant-modifier", modifier_placement::redundant_modifier),
    ("redundant-modifier-compact-source", compact_modifiers::redundant_modifier_compact_source),
    ("openjdk-annotation-location", modifier_placement::openjdk_annotation_location),
    ("missing-override-on-record-accessor", record_accessor_override),
    ("required-modifiers", required_modifiers::required_modifiers),
    ("unfinal-pattern-variable", pattern_finals::unfinal_pattern_variable),
    ("non-final-compile-time-constant", compile_time_constants::non_final_compile_time_constant),
];

const FINDS: [(&str, Find); 1] = [
    ("protected-in-final", protected_in_final::PROTECTED_IN_FINAL),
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
        ("annotation-use-style".to_owned(), CheckFactory::new(annotation_style)),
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
        ("interface-member-implied-modifier".to_owned(), CheckFactory::new(interface_member)),
    ])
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

fn interface_member(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mut on = BTreeSet::new();
    for (key, name) in INTERFACE_OPTIONS {
        if body.boolean_or(key, true)? {
            on.insert(name);
        }
    }
    built(body, interface_member_implied_modifier(InterfaceFlags(on)))
}
