//! The kinds of change that have a check at each place of a schema.

const REQUEST_BODY: &[&str] = &[
    "all-of-added", "became-enum", "became-not-nullable", "const-added", "const-changed",
    "contains-added", "content-encoding-changed", "content-media-type-changed",
    "content-schema-added", "dependent-required-added", "dependent-required-changed",
    "dependent-schema-added", "else-added", "enum-value-removed", "exclusive-max-decreased",
    "exclusive-max-set", "exclusive-min-increased", "exclusive-min-set", "if-added",
    "max-contains-decreased", "max-contains-set", "max-decreased", "max-items-decreased",
    "max-items-set", "max-length-decreased", "max-length-set", "max-properties-decreased",
    "max-properties-set", "max-set", "min-contains-increased", "min-contains-set",
    "min-increased", "min-items-increased", "min-items-set", "min-length-increased",
    "min-length-set", "min-properties-increased", "min-properties-set", "min-set",
    "multiple-of-changed", "multiple-of-set", "pattern-property-added", "property-names-added",
    "schema-became-false", "then-added", "type-changed", "unique-items-set", "any-of-removed",
    "one-of-removed", "unevaluated-items-added", "unevaluated-properties-added",
    "list-of-types-narrowed",
];

const REQUEST_PROPERTY: &[&str] = &[
    "all-of-added", "became-enum", "became-not-nullable", "became-required", "const-added",
    "const-changed", "contains-added", "content-encoding-changed", "content-media-type-changed",
    "content-schema-added", "dependent-required-added", "dependent-required-changed",
    "dependent-schema-added", "else-added", "enum-value-removed", "exclusive-max-decreased",
    "exclusive-max-set", "exclusive-min-increased", "exclusive-min-set", "if-added",
    "max-contains-decreased", "max-contains-set", "max-decreased", "max-items-decreased",
    "max-items-set", "max-length-decreased", "max-length-set", "max-properties-decreased",
    "max-properties-set", "max-set", "min-contains-increased", "min-contains-set",
    "min-increased", "min-items-increased", "min-items-set", "min-length-increased",
    "min-length-set", "min-properties-increased", "min-properties-set", "min-set",
    "multiple-of-changed", "multiple-of-set", "pattern-added", "pattern-property-added",
    "property-names-added", "schema-became-false", "then-added", "type-changed",
    "unique-items-set", "x-extensible-enum-value-removed", "became-required-with-default",
    "any-of-removed", "one-of-removed", "unevaluated-items-added",
    "unevaluated-properties-added", "list-of-types-narrowed",
];

const REQUEST_PARAMETER: &[&str] = &[
    "became-enum", "became-not-nullable", "enum-value-removed", "exclusive-max-decreased",
    "exclusive-max-set", "exclusive-min-increased", "exclusive-min-set",
    "max-contains-decreased", "max-contains-set", "max-decreased", "max-items-decreased",
    "max-items-set", "max-length-decreased", "max-length-set", "max-properties-decreased",
    "max-properties-set", "max-set", "min-contains-increased", "min-contains-set",
    "min-increased", "min-items-increased", "min-items-set", "min-length-increased",
    "min-length-set", "min-properties-increased", "min-properties-set", "min-set",
    "multiple-of-set", "pattern-added", "schema-became-false", "type-changed",
    "x-extensible-enum-value-removed", "list-of-types-narrowed",
];

const RESPONSE_BODY: &[&str] = &[
    "became-nullable", "const-changed", "const-removed", "contains-removed",
    "content-encoding-changed", "content-media-type-changed", "content-schema-removed",
    "dependent-required-changed", "dependent-required-removed", "dependent-schema-removed",
    "else-removed", "exclusive-max-increased", "exclusive-max-unset", "exclusive-min-decreased",
    "exclusive-min-unset", "if-removed", "max-contains-increased", "max-contains-unset",
    "max-increased", "max-items-increased", "max-items-unset", "max-length-increased",
    "max-length-unset", "max-properties-increased", "max-properties-unset", "max-unset",
    "min-contains-decreased", "min-contains-unset", "min-decreased", "min-items-decreased",
    "min-items-unset", "min-length-decreased", "min-length-unset", "min-properties-decreased",
    "min-properties-unset", "min-unset", "multiple-of-changed", "multiple-of-unset",
    "pattern-property-removed", "property-names-removed", "then-removed", "type-changed",
    "type-generalized", "unique-items-unset", "schema-became-false", "any-of-added",
    "one-of-added", "unevaluated-items-removed", "unevaluated-properties-removed",
    "list-of-types-widened",
];

const RESPONSE_PROPERTY: &[&str] = &[
    "became-not-enum", "became-nullable", "became-optional", "const-changed", "const-removed",
    "contains-removed", "content-encoding-changed", "content-media-type-changed",
    "content-schema-removed", "dependent-required-changed", "dependent-required-removed",
    "dependent-schema-removed", "else-removed", "enum-value-added", "exclusive-max-increased",
    "exclusive-max-unset", "exclusive-min-decreased", "exclusive-min-unset", "if-removed",
    "max-contains-increased", "max-contains-unset", "max-increased", "max-items-increased",
    "max-items-unset", "max-length-increased", "max-length-unset", "max-properties-increased",
    "max-properties-unset", "max-unset", "min-contains-decreased", "min-contains-unset",
    "min-decreased", "min-items-decreased", "min-items-unset", "min-length-decreased",
    "min-length-unset", "min-properties-decreased", "min-properties-unset", "min-unset",
    "multiple-of-changed", "multiple-of-unset", "pattern-property-removed", "pattern-removed",
    "property-names-removed", "schema-became-not-false", "then-removed", "type-changed",
    "type-generalized", "unique-items-unset", "any-of-added", "one-of-added",
    "unevaluated-items-removed", "unevaluated-properties-removed", "list-of-types-widened",
];

const RESPONSE_HEADER: &[&str] = &[
    "became-nullable", "exclusive-max-increased", "exclusive-max-unset",
    "exclusive-min-decreased", "exclusive-min-unset", "max-contains-increased",
    "max-contains-unset", "max-increased", "max-items-increased", "max-items-unset",
    "max-length-increased", "max-length-unset", "max-properties-increased",
    "max-properties-unset", "max-unset", "min-contains-decreased", "min-contains-unset",
    "min-decreased", "min-items-decreased", "min-items-unset", "min-length-decreased",
    "min-length-unset", "min-properties-decreased", "min-properties-unset", "min-unset",
    "multiple-of-unset", "schema-became-not-false", "type-generalized",
];

const REQUEST_PARAMETER_PROPERTY: &[&str] = &[
    "became-not-nullable", "enum-value-removed", "schema-became-false",
    "list-of-types-narrowed",
];

const REQUEST_HEADER_PROPERTY: &[&str] = &[
    "became-enum", "became-required",
];

/// The kinds with a check at the place whose check ids start with `prefix`.
#[must_use]
pub fn of(prefix: &str) -> &'static [&'static str] {
    match prefix {
        "request-body" => REQUEST_BODY,
        "request-property" => REQUEST_PROPERTY,
        "request-parameter" => REQUEST_PARAMETER,
        "response-body" => RESPONSE_BODY,
        "response-property" => RESPONSE_PROPERTY,
        "response-header" => RESPONSE_HEADER,
        "request-parameter-property" => REQUEST_PARAMETER_PROPERTY,
        "request-header-property" => REQUEST_HEADER_PROPERTY,
        _ => &[],
    }
}
