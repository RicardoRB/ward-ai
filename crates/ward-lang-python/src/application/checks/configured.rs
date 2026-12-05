//! The checks whose rule body carries a parameter besides the message.
use super::{with_body, with_limit};
use crate::domain::checks as c;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, CheckFactory, RuleBody};

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("statement-list".to_owned(), with_body(statement_list)),
        ("dunder-return".to_owned(), with_body(dunder_return)),
        ("percent-format".to_owned(), with_body(percent_format)),
        ("dot-format".to_owned(), with_body(dot_format)),
        ("else-after-jump".to_owned(), with_body(else_after_jump)),
        (
            "try-body-length".to_owned(),
            with_limit("max-try-statements", c::try_body_length),
        ),
        (
            "too-many-public-methods".to_owned(),
            with_limit("max-public-methods", c::too_many_public_methods),
        ),
    ])
}

fn statement_list(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    match body.required("problem")?.as_str() {
        "unnecessary-pass" => Ok(c::statement_list(false)),
        "unnecessary-ellipsis" => Ok(c::statement_list(true)),
        other => Err(BodyError::Invalid(format!("unknown problem '{other}'"))),
    }
}

fn else_after_jump(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    Ok(c::else_after_jump(body.required("jump")?))
}

fn dunder_return(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let expected = body.required("returns")?;
    c::dunder_return(
        body.required("method")?,
        &expected,
        body.boolean_or("non-negative", false)?,
    )
    .ok_or_else(|| BodyError::Invalid(format!("unknown type '{expected}'")))
}

fn percent_format(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::percent_format(problem.clone())
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn dot_format(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::dot_format(problem.clone())
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}
