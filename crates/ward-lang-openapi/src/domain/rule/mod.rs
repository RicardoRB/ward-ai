//! The lint rules over a loaded OpenAPI document, by their Ward name (the kebab-case of the
//! Spectral rule id).
use crate::domain::document::OpenApiDocument;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::Span;

mod description;
mod doc_equality;
mod document_schema;
mod enum_rules;
mod example_checks;
mod fields;
mod findings;
mod info;
mod javascript;
mod json_text;
mod markdown;
mod media_example;
mod nodes;
mod operation;
mod owasp_open_object;
mod owasp_parameter;
mod owasp_response;
mod owasp_schema;
mod owasp_scheme;
mod owasp_security;
mod owasp_server;
mod path;
mod path_params;
mod placement;
mod refs;
mod schema_example;
mod schema_problems;
mod security;
mod server;
mod server_variable;
mod tag;
mod unused_component;
mod url_syntax;

/// A violation of an OpenAPI rule.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OpenApiFinding {
    /// The project-relative path of the file the node is in, which may be a referenced file.
    pub file: String,
    /// Where the finding points: the value of the node it is about.
    pub span: Span,
    /// What is wrong.
    pub message: String,
}

/// One lint rule over a loaded OpenAPI document: the violations in it, each at the node it is
/// about.
pub type OpenApiRule = fn(&OpenApiDocument) -> Vec<OpenApiFinding>;

type Row = (&'static str, OpenApiRule);

/// Every implemented rule by name, in alphabetical order of the names.
#[must_use]
pub fn all() -> BTreeMap<&'static str, OpenApiRule> {
    let mut rules: Vec<Row> = Vec::new();
    rules.extend(structure_rules());
    rules.extend(oas3_rules());
    rules.extend(operation_rules());
    rules.extend(owasp_rules());
    rules.extend(owasp_limit_rules());
    rules.extend(owasp_inventory_rules());
    rules.extend(path_and_schema_rules());
    rules.into_iter().collect()
}

fn structure_rules() -> [Row; 11] {
    [
        ("array-items", refs::array_items),
        ("contact-properties", info::contact_properties),
        ("duplicated-entry-in-enum", enum_rules::duplicated),
        ("info-contact", info::contact),
        ("info-description", info::description),
        ("info-license", info::license),
        ("license-url", info::license_url),
        ("no-eval-in-markdown", markdown::no_eval),
        ("no-ref-siblings", refs::no_siblings),
        ("no-script-tags-in-markdown", markdown::no_script_tags),
        ("typed-enum", enum_rules::typed),
    ]
}

fn oas3_rules() -> [Row; 13] {
    [
        ("oas3-1-callbacks-in-webhook", placement::callbacks_in_webhook),
        ("oas3-1-servers-in-webhook", placement::servers_in_webhook),
        ("oas3-api-servers", server::api_servers),
        ("oas3-callbacks-in-callbacks", placement::callbacks_in_callbacks),
        ("oas3-examples-value-or-external-value", placement::example_value),
        ("oas3-operation-security-defined", security::operation_security_defined),
        ("oas3-parameter-description", description::parameter),
        ("oas3-schema", document_schema::oas3_schema),
        ("oas3-server-not-example-com", server::not_example),
        ("oas3-server-trailing-slash", server::trailing_slash),
        ("oas3-server-variables", server_variable::server_variables),
        ("oas3-unused-component", unused_component::unused),
        ("oas3-valid-media-example", media_example::valid_media_example),
    ]
}

fn operation_rules() -> [Row; 14] {
    [
        ("oas3-valid-schema-example", schema_example::valid_schema_example),
        ("openapi-tags", tag::openapi_tags),
        ("openapi-tags-alphabetical", tag::alphabetical),
        ("openapi-tags-uniqueness", tag::uniqueness),
        ("operation-description", operation::description),
        ("operation-operation-id", operation::operation_id),
        ("operation-operation-id-unique", operation::unique),
        ("operation-operation-id-valid-in-url", operation::valid_in_url),
        ("operation-parameters", operation::parameters),
        ("operation-singular-tag", tag::singular_tag),
        ("operation-success-response", operation::success_response),
        ("operation-tag-defined", tag::tag_defined),
        ("operation-tags", tag::operation_tags),
        ("tag-description", tag::description),
    ]
}

fn owasp_rules() -> [Row; 11] {
    [
        ("owasp-api1-2023-no-numeric-ids", owasp_parameter::no_numeric_ids),
        ("owasp-api2-2023-auth-insecure-schemes", owasp_scheme::insecure_schemes),
        ("owasp-api2-2023-jwt-best-practices", owasp_scheme::jwt_best_practices),
        ("owasp-api2-2023-no-api-keys-in-url", owasp_scheme::no_api_keys_in_url),
        ("owasp-api2-2023-no-credentials-in-url", owasp_parameter::no_credentials_in_url),
        ("owasp-api2-2023-no-http-basic", owasp_scheme::no_http_basic),
        ("owasp-api2-2023-read-restricted", owasp_security::read_restricted),
        ("owasp-api2-2023-short-lived-access-tokens", owasp_scheme::short_lived_tokens),
        ("owasp-api2-2023-write-restricted", owasp_security::write_restricted),
        (
            "owasp-api3-2023-constrained-additional-properties",
            owasp_open_object::constrained_additional_properties,
        ),
        (
            "owasp-api3-2023-constrained-unevaluated-properties",
            owasp_open_object::constrained_unevaluated_properties,
        ),
    ]
}

fn owasp_limit_rules() -> [Row; 12] {
    [
        ("owasp-api3-2023-no-additional-properties", owasp_open_object::no_additional_properties),
        ("owasp-api3-2023-no-unevaluated-properties", owasp_open_object::no_unevaluated_properties),
        ("owasp-api4-2023-array-limit", owasp_schema::array_limit),
        ("owasp-api4-2023-integer-format", owasp_schema::integer_format),
        ("owasp-api4-2023-integer-limit", owasp_schema::integer_limit),
        ("owasp-api4-2023-integer-limit-legacy", owasp_schema::integer_limit_legacy),
        ("owasp-api4-2023-rate-limit", owasp_response::rate_limit),
        ("owasp-api4-2023-rate-limit-responses-429", owasp_response::too_many_requests),
        ("owasp-api4-2023-rate-limit-retry-after", owasp_response::retry_after),
        ("owasp-api4-2023-string-limit", owasp_schema::string_limit),
        ("owasp-api4-2023-string-restricted", owasp_schema::string_restricted),
        ("owasp-api5-2023-admin-security-unique", owasp_security::admin_security_unique),
    ]
}

fn owasp_inventory_rules() -> [Row; 8] {
    [
        ("owasp-api7-2023-concerning-url-parameter", owasp_parameter::concerning_url_parameter),
        ("owasp-api8-2023-define-cors-origin", owasp_response::cors_origin),
        ("owasp-api8-2023-define-error-responses-401", owasp_response::unauthorized),
        ("owasp-api8-2023-define-error-responses-500", owasp_response::server_error),
        ("owasp-api8-2023-define-error-validation", owasp_response::error_validation),
        ("owasp-api8-2023-no-server-http", owasp_server::no_server_http),
        ("owasp-api9-2023-inventory-access", owasp_server::inventory_access),
        ("owasp-api9-2023-inventory-environment", owasp_server::inventory_environment),
    ]
}

fn path_and_schema_rules() -> [Row; 4] {
    [
        ("path-declarations-must-exist", path::declarations_must_exist),
        ("path-keys-no-trailing-slash", path::no_trailing_slash),
        ("path-not-include-query", path::no_query),
        ("path-params", path_params::path_params),
    ]
}
