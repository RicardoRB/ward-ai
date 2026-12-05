//! Turns ajv errors into the messages of the `schema` function of Spectral, which uses
//! `@stoplight/better-ajv-errors`: it groups the errors by the value they are about, drops the
//! redundant ones and words each as a sentence.
use super::error::SchemaError;
use super::{error_tree, wording};
use crate::domain::document::DocNode;
use std::collections::HashSet;

/// One message, with the path of the value it is about below the validated value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// The message.
    pub text: String,
    /// The property names and indexes from the validated value to the failing value.
    pub path: Vec<String>,
}

/// Words the errors of one validation the way Spectral's `schema` function does.
pub struct SchemaMessages;

impl SchemaMessages {
    /// Words the errors.
    ///
    /// `data` is the validated value; `property_path` is the path of the validated value in its
    /// document, whose last name stands for a failing root value.
    #[must_use]
    pub fn format(
        errors: &[SchemaError],
        data: &DocNode,
        property_path: &[String],
    ) -> Vec<Message> {
        let unmatched: HashSet<&str> = errors
            .iter()
            .filter(|error| {
                (error.keyword == "oneOf" || error.keyword == "anyOf") && error.combinator_unmatched
            })
            .map(|error| error.instance_path.as_str())
            .collect();
        error_tree::flatten(errors)
            .iter()
            .map(|error| message(error, data, property_path, &unmatched))
            .collect()
    }
}

fn message(
    error: &SchemaError,
    data: &DocNode,
    property_path: &[String],
    unmatched: &HashSet<&str>,
) -> Message {
    let pointer = error.instance_path.as_str();
    let last = pointer.rfind('/').map_or(pointer, |slash| &pointer[slash + 1..]);
    let mut text = describe_array_item(wording::of(error, data, property_path), last);
    if unmatched.contains(pointer) && text.ends_with(&format!(" in {}", error.keyword)) {
        text.push_str(". None of the schemas matched, see the other errors reported for this value");
    }
    let path = match pointer.chars().next() {
        None => Vec::new(),
        Some(first) => pointer[first.len_utf8()..]
            .split('/')
            .map(str::to_owned)
            .collect(),
    };
    Message { text, path }
}

fn describe_array_item(message: String, last: &str) -> String {
    if last.is_empty() || !last.chars().all(|c| c.is_ascii_digit()) {
        return message;
    }
    for suffix in ["\" property type", "\" property"] {
        let prefix = format!("\"{last}{suffix}");
        if let Some(rest) = message.strip_prefix(&prefix) {
            return format!("Item at index {last}{rest}");
        }
    }
    message
}
