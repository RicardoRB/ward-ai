//! The keywords of objects: size, `required`, and the dispatch to those of the properties.
use super::error::SchemaError;
use super::validator::{JsonSchemaValidator, Relax};
use super::{dependency_keywords, json_values, property_keywords};
use crate::domain::document::{DocNode, Kind};
use std::collections::HashSet;

/// Checks the object keywords in ajv order.
pub(super) fn check(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
    evaluated: &mut HashSet<String>,
) -> bool {
    chain!(
        validator,
        count(validator, schema, "maxProperties", data, path),
        count(validator, schema, "minProperties", data, path),
        required(validator, schema, data, path),
        dependency_keywords::dependent_required(validator, schema, data, path),
        dependency_keywords::dependencies(validator, schema, data, path),
        dependency_keywords::property_names(validator, schema, data, path),
        dependency_keywords::dependent_schemas(validator, schema, data, path),
        property_keywords::additional(validator, schema, data, path, evaluated),
        property_keywords::properties(validator, schema, data, path, evaluated),
        property_keywords::patterns(validator, schema, data, path, evaluated),
        property_keywords::unevaluated(validator, schema, data, path, evaluated)
    )
}

fn count(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    keyword: &str,
    data: &DocNode,
    path: &str,
) -> bool {
    let Some(limit) = schema.get(keyword).filter(|node| node.kind == Kind::Number) else {
        return true;
    };
    let bound = json_values::number(limit);
    let max = keyword == "maxProperties";
    let size = data.entries.len() as f64;
    if if max { size <= bound } else { size >= bound } {
        return true;
    }
    validator.errors.push(SchemaError::of(
        keyword,
        path,
        format!(
            "must NOT have {} than {} properties",
            if max { "more" } else { "fewer" },
            json_values::show(bound)
        ),
    ));
    false
}

fn required(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    let Some(names) = schema.get("required").filter(|node| node.kind == Kind::Array) else {
        return true;
    };
    let mut valid = true;
    for name in &names.items {
        if data.get(&name.text).is_none() && !relaxed(validator, schema, &name.text) {
            validator.errors.push(SchemaError::about(
                "required",
                path,
                format!("must have required property '{}'", name.text),
                &name.text,
            ));
            valid = false;
            if !validator.all_errors {
                return false;
            }
        }
    }
    valid
}

/// Whether the property is left out of `required` by `readOnly` or `writeOnly`.
fn relaxed(validator: &JsonSchemaValidator, schema: &DocNode, name: &str) -> bool {
    let flag = match validator.relax {
        Relax::ReadOnly => "readOnly",
        Relax::WriteOnly => "writeOnly",
        Relax::None => return false,
    };
    !validator.is_inside_not()
        && schema
            .get("properties")
            .and_then(|properties| properties.get(name))
            .is_some_and(|property| json_values::is_true(property.get(flag)))
}
