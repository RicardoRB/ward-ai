//! The `errorMessage` keyword of ajv-errors, in its form that maps keywords to messages.
use super::error::SchemaError;
use super::validator::JsonSchemaValidator;
use crate::domain::document::{DocNode, Entry, Kind};

/// Replaces the errors of this schema by the messages of `errorMessage`: a text replaces all of
/// them, an object replaces the errors of each keyword it names, at the same instance path.
///
/// `before` is how many errors there were before the schema was checked.
pub(super) fn apply(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    path: &str,
    before: usize,
) {
    let Some(messages) = schema.get("errorMessage") else {
        return;
    };
    if messages.kind == Kind::String && validator.errors.len() > before {
        validator.errors.truncate(before);
        validator
            .errors
            .push(SchemaError::of("errorMessage", path, messages.text.clone()));
    } else if messages.kind == Kind::Object {
        for entry in &messages.entries {
            by_keyword(&mut validator.errors, entry, path, before);
        }
    }
}

fn by_keyword(errors: &mut Vec<SchemaError>, entry: &Entry, path: &str, before: usize) {
    let mut matched = false;
    for index in (before..errors.len()).rev() {
        if errors[index].keyword == entry.key && errors[index].instance_path == path {
            errors.remove(index);
            matched = true;
        }
    }
    if matched {
        errors.push(SchemaError::of(
            "errorMessage",
            path,
            entry.value.text.clone(),
        ));
    }
}
