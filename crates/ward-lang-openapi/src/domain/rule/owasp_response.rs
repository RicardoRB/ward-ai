//! The OWASP rules about responses: rate limits, error responses and CORS.
use super::{OpenApiFinding, fields, findings, nodes};
use crate::domain::document::{DocNode, Kind, OpenApiDocument, View};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("owasp-api4-2023-rate-limit", rate_limit),
    ("owasp-api4-2023-rate-limit-responses-429", too_many_requests),
    ("owasp-api4-2023-rate-limit-retry-after", retry_after),
    ("owasp-api8-2023-define-cors-origin", cors_origin),
    ("owasp-api8-2023-define-error-responses-401", unauthorized),
    ("owasp-api8-2023-define-error-responses-500", server_error),
    ("owasp-api8-2023-define-error-validation", error_validation),
];

const RESPONSES: &str = "responses";
const HEADERS: &str = "headers";
const RATE_LIMITS: [&[&str]; 4] = [
    &["RateLimit"],
    &["RateLimit-Limit", "RateLimit-Reset"],
    &["X-RateLimit-Limit"],
    &["X-Rate-Limit-Limit"],
];
const VALIDATION: [&str; 3] = ["400", "422", "4XX"];

/// `owasp-api4-2023-rate-limit`: a 2xx or 4xx response names one rate limit header set.
pub(super) fn rate_limit(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let message = "All 2XX and 4XX responses should define rate limiting headers.";
    let mut found = Vec::new();
    for responses in responses(document) {
        for entry in responses.entries.iter().filter(|entry| entry.key.starts_with(['2', '4'])) {
            let response = document.resolve(&entry.value);
            match document.get(response, HEADERS, View::Resolved) {
                None => found.push(findings::at(response, message)),
                Some(headers) if !one_set(headers) => found.push(findings::at(headers, message)),
                Some(_) => {}
            }
        }
    }
    found
}

fn one_set(headers: &DocNode) -> bool {
    headers.kind == Kind::Object
        && RATE_LIMITS
            .iter()
            .filter(|set| set.iter().all(|name| headers.get(name).is_some()))
            .count()
            == 1
}

/// `owasp-api4-2023-rate-limit-retry-after`: a 429 with headers has Retry-After.
pub(super) fn retry_after(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    nodes::resolved(document, document.root())
        .into_iter()
        .filter(|located| located.key == RESPONSES)
        .filter_map(|located| located.node.get("429"))
        .filter_map(|response| document.get(response, HEADERS, View::Resolved))
        .filter(|headers| headers.kind == Kind::Object && headers.get("Retry-After").is_none())
        .map(|headers| findings::at(headers, "A 429 response should define a Retry-After header."))
        .collect()
}

/// `owasp-api4-2023-rate-limit-responses-429`: a 429 response with content exists.
pub(super) fn too_many_requests(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    with_content(document, "429", "Operation is missing rate limiting response in ")
}

/// `owasp-api8-2023-define-error-responses-401`: a 401 response with content exists.
pub(super) fn unauthorized(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    with_content(document, "401", "Operation is missing ")
}

/// `owasp-api8-2023-define-error-responses-500`: a 500 response with content exists.
pub(super) fn server_error(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    with_content(document, "500", "Operation is missing ")
}

fn with_content(document: &OpenApiDocument, code: &str, lead: &str) -> Vec<OpenApiFinding> {
    let mut found = Vec::new();
    for responses in responses(document) {
        found.extend(fields::require_truthy(
            document,
            responses,
            &format!("{lead}responses[{code}]."),
            &[code],
        ));
        let property = if responses.get(code).is_some() {
            format!("[{code}]")
        } else {
            format!("responses[{code}]")
        };
        found.extend(fields::require_truthy(
            document,
            responses,
            &format!("{lead}{property}.content."),
            &[code, "content"],
        ));
    }
    found
}

/// `owasp-api8-2023-define-error-validation`: a 400, 422 or 4XX response exists.
pub(super) fn error_validation(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    responses(document)
        .into_iter()
        .filter(|responses| {
            responses.kind != Kind::Object
                || !VALIDATION.iter().any(|code| responses.get(code).is_some())
        })
        .map(|responses| findings::at(responses, "Missing error response of either 400, 422 or 4XX."))
        .collect()
}

/// `owasp-api8-2023-define-cors-origin`: every headers object has the CORS header.
pub(super) fn cors_origin(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    nodes::resolved(document, document.root())
        .into_iter()
        .filter(|located| located.key == HEADERS)
        .flat_map(|located| {
            fields::require_truthy(
                document,
                located.node,
                "Header `headers.Access-Control-Allow-Origin` should be defined on all responses.",
                &["Access-Control-Allow-Origin"],
            )
        })
        .collect()
}

/// The `responses` objects below `paths`, in file order.
fn responses(document: &OpenApiDocument) -> Vec<&DocNode> {
    document
        .parts()
        .paths()
        .iter()
        .flat_map(|path| nodes::named(document, &path.value, RESPONSES))
        .collect()
}
