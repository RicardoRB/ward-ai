//! The checks on complexity, magic numbers and repetition.
use super::factories::{finder, value_finder};
use crate::domain::checks::magic::NoMagicNumbers;
use crate::domain::checks::npath;
use crate::domain::checks::repeated_block;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("swift-repeated-statement-block".to_owned(), finder(repeated_block::repeated_statement_block)),
        ("swift-n-path-complexity".to_owned(), value_finder("{value}", npath::n_path_complexity)),
        ("swift-no-magic-numbers".to_owned(), CheckFactory::new(|body| {
            let mut ignore = Vec::new();
            for entry in body.optional_strings("ignore-numbers")? {
                let number = entry.parse::<f64>().map_err(|_| BodyError::Invalid(format!("'ignore-numbers' entry '{entry}' is not a number")))?;
                ignore.push(number);
            }
            let parents = body.optional_strings("test-parent-classes")?;
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(NoMagicNumbers::new(&ignore, parents, message))))
        })),
    ]
}
