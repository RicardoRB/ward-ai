//! The checks on layout content.
use super::unit;
use crate::domain::rule::{ContentDescriptionCheck, HardcodedTextCheck};
use ward_analysis_engine::application::rule::CheckFactory;

pub(crate) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("android-hardcoded-text".to_owned(), unit(|_| Box::new(HardcodedTextCheck))),
        ("android-content-description".to_owned(), unit(|_| Box::new(ContentDescriptionCheck))),
    ]
}
