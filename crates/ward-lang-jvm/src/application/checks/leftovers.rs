//! The factories of the text block, usage distance, loop allocation, string builder capacity and
//! partial construction checks.
use super::typed::{built, plain};
use crate::domain::checks::annotations::annotated_member::{Criteria, annotated_member};
use crate::domain::checks::control_flow::loop_allocation;
use crate::domain::checks::concurrency::partial_construction::partial_construction;
use crate::domain::checks::finder_checks::TypedCheck;
use crate::domain::checks::strings::string_buffer_capacity::insufficient_string_buffer;
use crate::domain::checks::layout::text_block::text_block_format;
use crate::domain::checks::metrics::usage_distance::variable_declaration_usage_distance;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

const DEFAULT_DISTANCE: usize = 3;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("text-block-google-style-formatting".to_owned(), plain(text_block_format)),
        ("insufficient-string-buffer-declaration".to_owned(), plain(insufficient_string_buffer)),
        ("partial-construction".to_owned(), plain(partial_construction)),
        (
            "loop-allocation".to_owned(),
            CheckFactory::new(loop_allocation_check),
        ),
        ("annotated-member".to_owned(), CheckFactory::new(annotated)),
        (
            "variable-declaration-usage-distance".to_owned(),
            CheckFactory::new(usage_distance),
        ),
    ])
}

fn usage_distance(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let allowed = body.integer_or("allowed-distance", DEFAULT_DISTANCE)?;
    let ignore_finals = body.boolean_or("ignore-finals", true)?;
    built(body, variable_declaration_usage_distance(allowed, ignore_finals))
}

fn loop_allocation_check(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    Ok(BuiltCheck::Unit(Box::new(TypedCheck::new(
        body.required("message")?,
        loop_allocation::need(),
        loop_allocation::loop_allocation(),
    ))))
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
