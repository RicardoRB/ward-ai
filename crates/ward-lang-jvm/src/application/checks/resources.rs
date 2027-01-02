//! The factories of the resources checks.
use super::factories::{Plain, plain_and_low, typed_finder};
use crate::domain::checks::finder_checks::TypedHitCheck;
use crate::domain::checks::resources::{close_in_finally, close_resource, resource_copies};
use crate::domain::checks::resources::close_resource::Resources;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

/// Checks that decide from a name as written, so they report with low certainty.
const NAMED: [Plain; 1] = [
    ("copied-resource", resource_copies::copied_resource),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_and_low(&[], &NAMED);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("close-resource".to_owned(), CheckFactory::new(close_resource)),
        (
            "close-in-finally".to_owned(),
            typed_finder(close_in_finally::close_need, close_in_finally::close_in_finally),
        ),
    ])
}

fn close_resource(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let types = body.optional_strings("types")?;
    let resources = Resources {
        types: if types.is_empty() {
            ["java.lang.AutoCloseable".to_owned()].into()
        } else {
            types
        },
        ignored: body.optional_strings("ignored")?,
        created_here: body.boolean_or("created-here", false)?,
        exception_path: body.boolean_or("exception-path", false)?,
    };
    let check = TypedHitCheck::new(
        body.required("message")?,
        close_resource::need(),
        close_resource::close_resource(resources),
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}
