//! The checks whose rule body carries a parameter besides the message.
use super::{with_body, with_limit};
use crate::domain::checks as c;
use crate::domain::checks::support::FindCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("statement-list".to_owned(), with_body(statement_list)),
        ("dunder-return".to_owned(), with_body(dunder_return)),
        ("percent-format".to_owned(), with_body(percent_format)),
        ("dot-format".to_owned(), with_body(dot_format)),
        ("ancestor-check".to_owned(), with_body(ancestor_check)),
        ("class-protocol".to_owned(), with_body(class_protocol)),
        ("same-module-call".to_owned(), with_body(same_module_call)),
        ("class-override".to_owned(), with_body(class_override)),
        ("docstring".to_owned(), with_body(docstring)),
        ("handler-body".to_owned(), with_body(handler_body)),
        (
            "comparison-operator".to_owned(),
            with_body(comparison_operator),
        ),
        ("call-signature".to_owned(), with_body(call_signature)),
        ("class-hierarchy".to_owned(), with_body(class_hierarchy)),
        ("method-body".to_owned(), with_body(method_body)),
        ("class-limit".to_owned(), class_limit_factory()),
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

fn ancestor_check(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let inside = match body.required("mode")?.as_str() {
        "inside" => true,
        "outside" => false,
        other => return Err(BodyError::Invalid(format!("unknown mode '{other}'"))),
    };
    let pattern = body
        .string("text")?
        .map(|source| JavaRegex::new(&source).map_err(|e| BodyError::Invalid(e.to_string())))
        .transpose()?;
    let boundary = c::Boundary {
        allowed: body.optional_strings("allowed")?,
        stop: body.optional_strings("stop")?,
    };
    Ok(c::ancestor_check(
        body.strings("kinds")?,
        boundary,
        inside,
        pattern,
    ))
}

fn class_protocol(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::class_protocol(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn same_module_call(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::same_module_call(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn class_override(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::class_override(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn docstring(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::docstring_check(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn comparison_operator(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::comparison_operator(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn handler_body(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    if body.boolean_or("unless-later", false)? {
        return Err(BodyError::Invalid(
            "unless-later needs the project class bases of the scopes view".to_owned(),
        ));
    }
    let pattern =
        JavaRegex::new(&body.required("body")?).map_err(|e| BodyError::Invalid(e.to_string()))?;
    Ok(c::handler_body(pattern, body.boolean_or("sole", false)?))
}

fn call_signature(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::call_signature(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn class_hierarchy(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::class_hierarchy(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

fn method_body(body: &RuleBody) -> Result<c::support::FindBoxed, BodyError> {
    let problem = body.required("problem")?;
    c::method_body(&problem)
        .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))
}

/// The class limits: `min` for public-methods, `max` for the others; the message names both.
fn class_limit_factory() -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let problem = body.required("problem")?;
        let key = if problem == "public-methods" {
            "min"
        } else {
            "max"
        };
        let limit = body.integer(key)?;
        let message = body
            .required("message")?
            .replace("{min}", &limit.to_string())
            .replace("{max}", &limit.to_string());
        let find = c::class_limit(&problem, limit)
            .ok_or_else(|| BodyError::Invalid(format!("unknown problem '{problem}'")))?;
        Ok(BuiltCheck::Unit(Box::new(FindCheck::new(message, find))))
    })
}
