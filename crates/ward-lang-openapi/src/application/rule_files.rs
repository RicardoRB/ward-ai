//! The bundled OpenAPI rule files, in the order of `OpenApiRuleFiles.java`.

/// The name and the text of each rule file.
pub const OPENAPI_RULE_FILES: &[(&str, &str)] = &[
    ("rules/openapi/descriptions.toml", include_str!("../../resources/rules/openapi/descriptions.toml")),
    ("rules/openapi/information.toml", include_str!("../../resources/rules/openapi/information.toml")),
    ("rules/openapi/operations.toml", include_str!("../../resources/rules/openapi/operations.toml")),
    ("rules/openapi/owasp.toml", include_str!("../../resources/rules/openapi/owasp.toml")),
    ("rules/openapi/schemas.toml", include_str!("../../resources/rules/openapi/schemas.toml")),
    ("rules/openapi/security.toml", include_str!("../../resources/rules/openapi/security.toml")),
    ("rules/openapi/tags.toml", include_str!("../../resources/rules/openapi/tags.toml")),
    ("rules/openapi/validation.toml", include_str!("../../resources/rules/openapi/validation.toml")),
];
