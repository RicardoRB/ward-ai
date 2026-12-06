//! The factories of the modifier and annotation placement checks.
use super::typed::{built, plain};
use crate::domain::checks::modifier_style::{StyleOptions, annotation_use_style};
use crate::domain::checks::modifiers;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "modifier-order".to_owned(),
            plain(modifiers::modifier_order),
        ),
        (
            "redundant-modifier".to_owned(),
            plain(modifiers::redundant_modifier),
        ),
        (
            "openjdk-annotation-location".to_owned(),
            plain(modifiers::openjdk_annotation_location),
        ),
        (
            "annotation-location".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    modifiers::annotation_location(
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
