//! The OWASP rules about the limits of arrays, strings and integers.
use super::{OpenApiFinding, findings, nodes};
use crate::domain::document::{DocNode, Kind, OpenApiDocument};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("owasp-api4-2023-array-limit", array_limit),
    ("owasp-api4-2023-integer-format", integer_format),
    ("owasp-api4-2023-integer-limit", integer_limit),
    ("owasp-api4-2023-integer-limit-legacy", integer_limit_legacy),
    ("owasp-api4-2023-string-limit", string_limit),
    ("owasp-api4-2023-string-restricted", string_restricted),
];

/// `owasp-api4-2023-array-limit`: an array schema has `maxItems`.
pub(super) fn array_limit(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    require(
        document,
        "array",
        |schema| schema.get("maxItems").is_some(),
        "Schema of type array must specify maxItems.",
    )
}

/// `owasp-api4-2023-string-limit`: a string schema has a maximum length, enum or const.
pub(super) fn string_limit(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    require(
        document,
        "string",
        |schema| has_any(schema, &["maxLength", "enum", "const"]),
        "Schema of type string must specify maxLength, enum, or const.",
    )
}

/// `owasp-api4-2023-string-restricted`: a string schema has a format, pattern or enum.
pub(super) fn string_restricted(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    require(
        document,
        "string",
        |schema| has_any(schema, &["format", "pattern", "enum", "const"]),
        "Schema of type string should specify a format, pattern, enum, or const.",
    )
}

/// `owasp-api4-2023-integer-limit`: in 3.1 an integer has exactly one bound each way.
pub(super) fn integer_limit(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    if !document.is_version31() {
        return Vec::new();
    }
    require(
        document,
        "integer",
        |schema| {
            exactly_one(schema, "minimum", "exclusiveMinimum")
                && exactly_one(schema, "maximum", "exclusiveMaximum")
        },
        "Schema of type integer must specify minimum and maximum.",
    )
}

/// `owasp-api4-2023-integer-limit-legacy`: in 3.0 an integer has both bounds.
pub(super) fn integer_limit_legacy(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    if document.is_version31() {
        return Vec::new();
    }
    require(
        document,
        "integer",
        |schema| schema.get("minimum").is_some() && schema.get("maximum").is_some(),
        "Schema of type integer must specify minimum and maximum.",
    )
}

/// `owasp-api4-2023-integer-format`: an integer schema has a `format`.
pub(super) fn integer_format(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    require(
        document,
        "integer",
        |schema| schema.get("format").is_some(),
        "Schema of type integer must specify format (int32 or int64).",
    )
}

fn require(
    document: &OpenApiDocument,
    type_name: &str,
    satisfied: impl Fn(&DocNode) -> bool,
    message: &str,
) -> Vec<OpenApiFinding> {
    nodes::resolved(document, document.root())
        .into_iter()
        .map(|located| located.node)
        .filter(|node| has_type(document, node, type_name) && !satisfied(node))
        .map(|node| findings::at(node, message))
        .collect()
}

fn has_type(document: &OpenApiDocument, node: &DocNode, type_name: &str) -> bool {
    let Some(declared) = node.get("type").filter(|_| node.kind == Kind::Object) else {
        return false;
    };
    match declared.kind {
        Kind::String => declared.text == type_name,
        Kind::Array => {
            document.is_version31() && declared.items.iter().any(|item| item.text == type_name)
        }
        _ => false,
    }
}

fn has_any(node: &DocNode, keys: &[&str]) -> bool {
    keys.iter().any(|key| node.get(key).is_some())
}

fn exactly_one(node: &DocNode, first: &str, second: &str) -> bool {
    node.get(first).is_some() != node.get(second).is_some()
}
