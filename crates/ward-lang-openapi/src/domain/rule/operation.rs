//! The rules about each operation: description, operationId, responses and parameters.
use super::{OpenApiFinding, fields, findings, javascript};
use crate::domain::document::{DocNode, Entry, Kind, OpenApiDocument, View};
use std::collections::HashSet;
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("operation-description", description),
    ("operation-operation-id", operation_id),
    ("operation-operation-id-unique", unique),
    ("operation-operation-id-valid-in-url", valid_in_url),
    ("operation-parameters", parameters),
    ("operation-success-response", success_response),
];

const OPERATION_ID: &str = "operationId";
const FIRST_SUCCESS: f64 = 200.0;
const AFTER_REDIRECT: f64 = 400.0;
const URL_PUNCTUATION: &str = "-._~:/?#[]@!$&'()*+,;=";

/// `operation-description`: every operation has a non-empty description.
pub(super) fn description(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    required(
        document,
        "Operation \"description\" must be present and non-empty string.",
        "description",
    )
}

/// `operation-operation-id`: every operation has an operationId.
pub(super) fn operation_id(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    required(document, "Operation must have \"operationId\".", OPERATION_ID)
}

fn required(document: &OpenApiDocument, message: &str, field: &str) -> Vec<OpenApiFinding> {
    document
        .parts()
        .operations()
        .iter()
        .flat_map(|operation| fields::require_truthy(document, operation.node, message, &[field]))
        .collect()
}

/// `operation-operation-id-valid-in-url`: an operationId has URL-safe characters only.
pub(super) fn valid_in_url(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    document
        .parts()
        .operations()
        .iter()
        .filter_map(|operation| document.get(operation.node, OPERATION_ID, View::Resolved))
        .filter(|id| id.kind == Kind::String && !id.text.chars().all(url_safe))
        .map(|id| {
            findings::at(
                id,
                "operationId must not contain characters that are invalid when used in URL.",
            )
        })
        .collect()
}

fn url_safe(character: char) -> bool {
    character.is_ascii_alphanumeric() || URL_PUNCTUATION.contains(character)
}

/// `operation-operation-id-unique`: an operationId is not used twice.
pub(super) fn unique(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut seen = HashSet::new();
    document
        .parts()
        .operations()
        .iter()
        .filter_map(|operation| document.get(operation.node, OPERATION_ID, View::Resolved))
        .filter(|id| !seen.insert(format!("{:?}:{}", id.kind, id.text)))
        .map(|id| findings::at(id, "Every operation must have unique \"operationId\"."))
        .collect()
}

/// `operation-success-response`: an operation has a 2xx or 3xx response.
pub(super) fn success_response(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    document
        .parts()
        .operations()
        .iter()
        .filter_map(|operation| document.get(operation.node, "responses", View::Resolved))
        .filter(|responses| responses.kind == Kind::Object)
        .filter(|responses| !responses.entries.iter().any(success))
        .map(|responses| {
            findings::at(responses, "Operation must have at least one \"2xx\" or \"3xx\" response.")
        })
        .collect()
}

fn success(response: &Entry) -> bool {
    if response.key == "2XX" || response.key == "3XX" {
        return true;
    }
    let code = javascript::number(&response.key);
    (FIRST_SUCCESS..AFTER_REDIRECT).contains(&code)
}

/// `operation-parameters`: an operation never repeats a name and location.
pub(super) fn parameters(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    document
        .parts()
        .operations()
        .iter()
        .filter_map(|operation| document.get(operation.node, "parameters", View::Resolved))
        .filter(|parameters| parameters.kind == Kind::Array)
        .flat_map(|parameters| duplicates(document, parameters))
        .collect()
}

fn duplicates(document: &OpenApiDocument, parameters: &DocNode) -> Vec<OpenApiFinding> {
    let mut found = Vec::new();
    if parameters.items.len() < 2 {
        return found;
    }
    let mut seen = HashSet::new();
    let mut body = Vec::new();
    let mut form = Vec::new();
    for item in &parameters.items {
        let parameter = document.resolve(item);
        if parameter.kind != Kind::Object || parameter.reference().is_some() {
            continue;
        }
        let fingerprint = format!(
            "{}-{}",
            javascript::text(parameter, "in"),
            javascript::text(parameter, "name")
        );
        if !seen.insert(fingerprint) {
            found.push(findings::at(
                parameter,
                "A parameter in this operation already exposes the same combination of \"name\" and \"in\" values.",
            ));
        }
        match parameter.string("in") {
            Some("body") => body.push(parameter),
            Some("formData") => form.push(parameter),
            _ => {}
        }
    }
    found.extend(body_problems(parameters, &body, &form));
    found
}

fn body_problems(
    parameters: &DocNode,
    body: &[&DocNode],
    form: &[&DocNode],
) -> Vec<OpenApiFinding> {
    let mut found = Vec::new();
    if !body.is_empty() && !form.is_empty() {
        found.push(findings::at(
            parameters,
            "Operation must not have both \"in:body\" and \"in:formData\" parameters.",
        ));
    }
    found.extend(body.iter().skip(1).map(|extra| {
        findings::at(
            extra,
            "Operation must not have more than a single instance of the \"in:body\" parameter.",
        )
    }));
    found
}
