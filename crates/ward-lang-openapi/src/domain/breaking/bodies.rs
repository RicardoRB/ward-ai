//! Reads the request body of an operation and its media types as the resolved document shows.
use super::operation_index::Op;
use crate::domain::document::{DocNode, Entry, OpenApiDocument};

/// The request body of `operation`, with its references followed.
#[must_use]
pub fn request(document: &OpenApiDocument, operation: &Op) -> Option<DocNode> {
    operation
        .node
        .get("requestBody")
        .map(|body| document.resolve(body).clone())
}

/// Whether the body or parameter node says `required: true`.
#[must_use]
pub fn required(node: &DocNode) -> bool {
    node.get("required").is_some_and(|value| value.text == "true")
}

/// The media types of a body: the entries of its `content`, with references followed.
#[must_use]
pub fn media_types(document: &OpenApiDocument, body: &DocNode) -> Vec<Entry> {
    body.get("content")
        .map_or_else(Vec::new, |content| document.resolve(content).entries.clone())
}

/// The media type entry named `name`, if any, with references followed.
#[must_use]
pub fn media_type(document: &OpenApiDocument, body: &DocNode, name: &str) -> Option<DocNode> {
    media_types(document, body)
        .into_iter()
        .find(|entry| entry.key == name)
        .map(|entry| document.resolve(&entry.value).clone())
}

/// The schema of a media type, with references followed, if any.
#[must_use]
pub fn schema(document: &OpenApiDocument, media_type: &DocNode) -> Option<DocNode> {
    media_type
        .get("schema")
        .map(|schema| document.resolve(schema).clone())
}
