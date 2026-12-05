//! The `type` keyword, with `nullable` of OpenAPI 3.0.
use super::error::SchemaError;
use super::json_values;
use super::validator::JsonSchemaValidator;
use crate::domain::document::{DocNode, Kind};

/// Checks the type of `data`; `nullable: true` also lets null through.
pub(super) fn check(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    let types = declared(schema);
    if types.is_empty() {
        return true;
    }
    let nullable_schema = json_values::is_true(schema.get("nullable"));
    if (data.kind == Kind::Null && nullable_schema) || types.iter().any(|t| matches(t, data)) {
        return true;
    }
    let mut shown = types;
    if nullable_schema && !shown.iter().any(|t| t == "null") {
        shown.push("null".to_owned());
    }
    validator.errors.push(SchemaError::of(
        "type",
        path,
        format!("must be {}", shown.join(",")),
    ));
    false
}

/// The type names a schema declares, in order.
pub(super) fn declared(schema: &DocNode) -> Vec<String> {
    match schema.get("type") {
        Some(node) if node.kind == Kind::String => vec![node.text.clone()],
        Some(node) if node.kind == Kind::Array => {
            node.items.iter().map(|item| item.text.clone()).collect()
        }
        _ => Vec::new(),
    }
}

fn matches(type_name: &str, data: &DocNode) -> bool {
    match type_name {
        "string" => data.kind == Kind::String,
        "number" => data.kind == Kind::Number,
        "integer" => data.kind == Kind::Number && json_values::is_integer(data),
        "boolean" => data.kind == Kind::Boolean,
        "null" => data.kind == Kind::Null,
        "array" => data.kind == Kind::Array,
        "object" => data.kind == Kind::Object,
        _ => false,
    }
}
