//! The keywords of numbers and strings, and the dispatch to those of arrays and objects.
use super::error::SchemaError;
use super::validator::JsonSchemaValidator;
use super::{array_keywords, formats, json_values, number_keywords, object_keywords};
use crate::domain::document::{DocNode, Kind};
use std::collections::HashSet;
use ward_analysis_engine::domain::regex::JavaRegex;

/// Checks the keywords that apply to the kind of `data`.
pub(super) fn check(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
    evaluated: &mut HashSet<String>,
) -> bool {
    match data.kind {
        Kind::Number => number_keywords::check(validator, schema, data, path),
        Kind::String => strings(validator, schema, &data.text, path),
        Kind::Array => array_keywords::check(validator, schema, data, path),
        Kind::Object => object_keywords::check(validator, schema, data, path, evaluated),
        _ => true,
    }
}

fn strings(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    text: &str,
    path: &str,
) -> bool {
    chain!(
        validator,
        length(validator, schema, "maxLength", text, path),
        length(validator, schema, "minLength", text, path),
        pattern(validator, schema, text, path),
        format(validator, schema, text, path)
    )
}

fn length(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    keyword: &str,
    text: &str,
    path: &str,
) -> bool {
    let Some(limit) = schema.get(keyword).filter(|node| node.kind == Kind::Number) else {
        return true;
    };
    let bound = json_values::number(limit);
    let max = keyword == "maxLength";
    let size = json_values::length(text) as f64;
    if if max { size <= bound } else { size >= bound } {
        return true;
    }
    validator.errors.push(SchemaError::of(
        keyword,
        path,
        format!(
            "must NOT have {} than {} characters",
            if max { "more" } else { "fewer" },
            json_values::show(bound)
        ),
    ));
    false
}

fn pattern(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    text: &str,
    path: &str,
) -> bool {
    let Some(expression) = schema.get("pattern").filter(|node| node.kind == Kind::String) else {
        return true;
    };
    match JavaRegex::new(&expression.text) {
        Ok(regex) if !regex.is_match(text) => {}
        _ => return true,
    }
    validator.errors.push(SchemaError::of(
        "pattern",
        path,
        format!("must match pattern \"{}\"", expression.text),
    ));
    false
}

fn format(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    text: &str,
    path: &str,
) -> bool {
    let Some(format) = schema.get("format").filter(|node| node.kind == Kind::String) else {
        return true;
    };
    if !validator.formats || formats::valid(&format.text, text) {
        return true;
    }
    validator.errors.push(SchemaError::of(
        "format",
        path,
        format!("must match format \"{}\"", format.text),
    ));
    false
}
