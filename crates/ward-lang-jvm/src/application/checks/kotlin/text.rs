//! Builds the Kotlin checks of the `text` family from their rule bodies.
use crate::domain::checks::kotlin::text::{
    LineEndingCheck, NewLineAtEndOfFileCheck, NoTabsCheck, TrailingWhitespaceCheck,
};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

fn line_ending(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let message = body.required("message")?;
    Ok(BuiltCheck::Unit(Box::new(LineEndingCheck { message })))
}

fn new_line_at_end_of_file(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let message = body.required("message")?;
    Ok(BuiltCheck::Unit(Box::new(NewLineAtEndOfFileCheck {
        message,
    })))
}

fn no_tabs(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let message = body.required("message")?;
    Ok(BuiltCheck::Unit(Box::new(NoTabsCheck { message })))
}

fn trailing_whitespace(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let message = body.required("message")?;
    Ok(BuiltCheck::Unit(Box::new(TrailingWhitespaceCheck {
        message,
    })))
}

/// The checks of this family, by name.
pub(crate) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("kotlin-line-ending".to_owned(), CheckFactory::new(line_ending)),
        (
            "kotlin-new-line-at-end-of-file".to_owned(),
            CheckFactory::new(new_line_at_end_of_file),
        ),
        ("kotlin-no-tabs".to_owned(), CheckFactory::new(no_tabs)),
        (
            "kotlin-trailing-whitespace".to_owned(),
            CheckFactory::new(trailing_whitespace),
        ),
    ])
}
