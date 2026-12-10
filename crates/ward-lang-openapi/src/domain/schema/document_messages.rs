//! The messages of `oasDocumentSchema` of Spectral for the errors of a whole document: one message
//! for each error but the `if` ones, worded without grouping.
use super::error::SchemaError;
use super::pointers::Pointers;
use super::schema_messages::Message;
use super::wording;
use crate::domain::document::{DocNode, Kind};

const ADDITIONAL: &str = "additionalProperties";

/// Words the errors of validating a whole document against an OpenAPI schema.
pub struct DocumentSchemaMessages;

impl DocumentSchemaMessages {
    /// Words the errors; `input` is the validated document.
    #[must_use]
    pub fn format(errors: &[SchemaError], input: &DocNode) -> Vec<Message> {
        errors
            .iter()
            .filter(|error| error.keyword != "if")
            .map(|error| message(error, input))
            .collect()
    }
}

fn message(error: &SchemaError, input: &DocNode) -> Message {
    let mut path = Vec::new();
    let mut property: Option<&str> = None;
    if let Some(first) = error.instance_path.chars().next() {
        for segment in error.instance_path[first.len_utf8()..].split('/') {
            path.push(segment.replace("~1", "/").replace("~0", "~"));
            property = Some(segment);
        }
    }
    if error.keyword == ADDITIONAL {
        path.push(error.detail.clone());
    }
    let text = match error.keyword.as_str() {
        ADDITIONAL => format!("Property \"{}\" is not expected to be here", error.detail),
        "enum" => enumeration(error, input, property),
        "errorMessage" => error.message.replace("{{property}}", property.unwrap_or("")),
        _ => clean(property, &error.message),
    };
    Message { text, path }
}

fn enumeration(error: &SchemaError, input: &DocNode, property: Option<&str>) -> String {
    let printed: Vec<String> = error.allowed.iter().map(wording::allowed).collect();
    let suggestion = match Pointers::at(input, &error.instance_path) {
        Some(value) if value.kind == Kind::String => wording::suggestion(&value.text, &error.allowed),
        _ => String::new(),
    };
    format!(
        "{}: {}{suggestion}",
        clean(property, &error.message),
        printed.join(", ")
    )
}

fn clean(property: Option<&str>, message: &str) -> String {
    let cleaned = message.replace(['\'', '"'], "\"").replace("NOT", "not");
    match property {
        None => cleaned,
        Some(name) => format!("\"{name}\" property {cleaned}"),
    }
}
