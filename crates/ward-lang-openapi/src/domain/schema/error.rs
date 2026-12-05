//! A failure of a JSON Schema keyword, shaped like an ajv error.
use crate::domain::document::DocNode;

/// A failure of a JSON Schema keyword, shaped like an ajv error.
#[derive(Debug, Clone)]
pub struct SchemaError {
    /// The keyword that failed, such as `type` or `required`.
    pub keyword: String,
    /// The JSON pointer of the failing value inside the validated data.
    pub instance_path: String,
    /// The ajv message, such as `must be string`.
    pub message: String,
    /// The missing or additional property name, or empty.
    pub detail: String,
    /// The allowed values of an `enum`, or empty.
    pub allowed: Vec<DocNode>,
    /// Whether a `oneOf` or `anyOf` had no passing schema.
    pub combinator_unmatched: bool,
}

impl SchemaError {
    /// An error with nothing but a message.
    pub(super) fn of(keyword: &str, instance_path: &str, message: impl Into<String>) -> Self {
        Self {
            keyword: keyword.to_owned(),
            instance_path: instance_path.to_owned(),
            message: message.into(),
            detail: String::new(),
            allowed: Vec::new(),
            combinator_unmatched: false,
        }
    }

    /// An error about the property `detail`.
    pub(super) fn about(
        keyword: &str,
        path: &str,
        message: impl Into<String>,
        detail: &str,
    ) -> Self {
        Self {
            detail: detail.to_owned(),
            ..Self::of(keyword, path, message)
        }
    }
}
