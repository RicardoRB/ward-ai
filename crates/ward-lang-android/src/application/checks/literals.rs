//! The checks on literal values.
use super::unit;
use crate::domain::rule::{CleartextUrlCheck, HardcodedValueCheck};
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory};

pub(crate) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("android-cleartext-url".to_owned(), unit(|_| Box::new(CleartextUrlCheck))),
        (
            "android-hardcoded-value".to_owned(),
            CheckFactory::new(|body| {
                let check = HardcodedValueCheck::new(&body.required("names")?, body.required("message")?)
                    .map_err(|_| BodyError::Invalid("names is not a regular expression".to_owned()))?;
                Ok(BuiltCheck::Unit(Box::new(check)))
            }),
        ),
    ]
}
