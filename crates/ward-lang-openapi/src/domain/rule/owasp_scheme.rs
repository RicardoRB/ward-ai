//! The OWASP rules about security schemes: weak schemes, keys in URLs and token lifetime.
use super::{OpenApiFinding, fields, findings, nodes};
use crate::domain::document::{DocNode, Kind, OpenApiDocument};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("owasp-api2-2023-auth-insecure-schemes", insecure_schemes),
    ("owasp-api2-2023-jwt-best-practices", jwt_best_practices),
    ("owasp-api2-2023-no-api-keys-in-url", no_api_keys_in_url),
    ("owasp-api2-2023-no-http-basic", no_http_basic),
    ("owasp-api2-2023-short-lived-access-tokens", short_lived_tokens),
];

const SCHEMES: &str = "securitySchemes";

/// `owasp-api2-2023-no-http-basic`: no scheme is HTTP Basic.
pub(super) fn no_http_basic(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    document
        .parts()
        .component(SCHEMES)
        .iter()
        .filter_map(|scheme| document.resolve(&scheme.value).get("scheme"))
        .filter(|value| value.kind == Kind::String && value.text.contains("basic"))
        .map(|value| {
            findings::at(
                value,
                "Security scheme uses HTTP Basic. Use a more secure authentication method, like OAuth 2, or OpenID.",
            )
        })
        .collect()
}

/// `owasp-api2-2023-no-api-keys-in-url`: an API key is not sent in the path or query.
pub(super) fn no_api_keys_in_url(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    schemes(document, "apiKey")
        .into_iter()
        .filter_map(|scheme| scheme.get("in").filter(|value| value.kind == Kind::String))
        .filter(|value| value.text == "path" || value.text == "query")
        .map(|value| {
            findings::at(
                value,
                format!(
                    "API Key passed in URL: \"{}\" must not match the pattern \"^(path|query)$\".",
                    value.text
                ),
            )
        })
        .collect()
}

/// `owasp-api2-2023-auth-insecure-schemes`: no HTTP scheme is negotiate or oauth.
pub(super) fn insecure_schemes(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    schemes(document, "http")
        .into_iter()
        .filter_map(|scheme| scheme.get("scheme").filter(|value| value.kind == Kind::String))
        .filter(|value| value.text == "negotiate" || value.text == "oauth")
        .map(|value| {
            findings::at(
                value,
                format!("Authentication scheme is considered outdated or insecure: {}.", value.text),
            )
        })
        .collect()
}

/// `owasp-api2-2023-jwt-best-practices`: an OAuth 2 or JWT scheme names RFC8725.
pub(super) fn jwt_best_practices(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let message = "Security schemes using JWTs must explicitly declare support for RFC8725 in the description.";
    let mut found = Vec::new();
    for entry in document.parts().component(SCHEMES) {
        let scheme = document.resolve(&entry.value);
        let jwt = scheme
            .get("bearerFormat")
            .is_some_and(|format| format.text == "jwt" || format.text == "JWT");
        if scheme.kind != Kind::Object || !(is_type(scheme, "oauth2") || jwt) {
            continue;
        }
        found.extend(fields::require_truthy(document, scheme, message, &["description"]));
        if let Some(description) = scheme
            .get("description")
            .filter(|text| text.kind == Kind::String && !text.text.contains("RFC8725"))
        {
            found.push(findings::at(description, message));
        }
    }
    found
}

/// `owasp-api2-2023-short-lived-access-tokens`: an OAuth 2 flow has a refresh URL.
pub(super) fn short_lived_tokens(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut found = Vec::new();
    for entry in document.parts().component(SCHEMES) {
        let scheme = document.resolve(&entry.value);
        if !is_type(scheme, "oauth2") {
            continue;
        }
        let Some(flows) = scheme.get("flows") else {
            continue;
        };
        for flow in document.resolve(flows).children() {
            found.extend(fields::require_truthy(
                document,
                flow,
                "Authentication scheme does not appear to support refresh tokens, meaning access tokens likely do not expire.",
                &["refreshUrl"],
            ));
        }
    }
    found
}

fn is_type(scheme: &DocNode, type_name: &str) -> bool {
    scheme.kind == Kind::Object && scheme.get("type").is_some_and(|value| value.text == type_name)
}

/// The scheme objects of the given type under any `securitySchemes` key.
fn schemes<'a>(document: &'a OpenApiDocument, type_name: &str) -> Vec<&'a DocNode> {
    nodes::resolved(document, document.root())
        .into_iter()
        .filter(|located| located.key == SCHEMES)
        .flat_map(|located| located.node.children())
        .map(|child| document.resolve(child))
        .filter(|scheme| is_type(scheme, type_name))
        .collect()
}
