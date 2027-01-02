//! The OWASP rules about parameters: guessable ids, credentials in URLs and URL parameters.
use super::{OpenApiFinding, fields, findings, nodes};
use crate::domain::document::{DocNode, Kind, OpenApiDocument, View};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("owasp-api1-2023-no-numeric-ids", no_numeric_ids),
    ("owasp-api2-2023-no-credentials-in-url", no_credentials_in_url),
    ("owasp-api7-2023-concerning-url-parameter", concerning_url_parameter),
];

const PARAMETERS: &str = "parameters";
const ID_ENDINGS: [&str; 3] = ["_id", "Id", "-id"];
const URL_ENDINGS: [&str; 3] = ["_url", "Url", "-url"];
const CREDENTIAL_WORDS: [&str; 7] =
    ["clientsecret", "client_secret", "token", "password", "secret", "apikey", "api-key"];

/// `owasp-api1-2023-no-numeric-ids`: an id parameter is not an integer schema.
pub(super) fn no_numeric_ids(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut found = Vec::new();
    for parameter in parameters_under_paths(document) {
        let name = parameter.get("name").filter(|name| name.kind == Kind::String);
        let schema = document.get(parameter, "schema", View::Resolved);
        if let (Some(name), Some(schema)) = (name, schema)
            && is_id(&name.text)
            && integer_or_untyped(schema)
        {
            found.push(findings::at(
                schema,
                "Use random IDs that cannot be guessed. UUIDs are preferred but any other random string will do.",
            ));
        }
    }
    found
}

fn is_id(name: &str) -> bool {
    name == "id" || ID_ENDINGS.iter().any(|ending| name.ends_with(ending))
}

/// The schema of the rule rejects an object without a `type`, which matches vacuously.
fn integer_or_untyped(schema: &DocNode) -> bool {
    schema.kind != Kind::Object || schema.get("type").is_none_or(|declared| declared.text == "integer")
}

/// `owasp-api2-2023-no-credentials-in-url`: no query or path parameter is a secret.
pub(super) fn no_credentials_in_url(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    parameters(document, document.root())
        .into_iter()
        .filter(|parameter| {
            parameter.get("in").is_some_and(|place| {
                place.kind == Kind::String
                    && (place.text.contains("query") || place.text.contains("path"))
            })
        })
        .filter_map(|parameter| parameter.get("name").filter(|name| name.kind == Kind::String))
        .filter(|name| credential(&name.text))
        .map(|name| {
            findings::at(
                name,
                format!("Security credentials detected in path parameter: {}.", name.text),
            )
        })
        .collect()
}

fn credential(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    CREDENTIAL_WORDS.iter().any(|word| lower.contains(word))
}

/// `owasp-api7-2023-concerning-url-parameter`: a parameter name suggests a URL.
pub(super) fn concerning_url_parameter(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let parts = document.parts();
    let mut owners: Vec<&DocNode> = parts
        .paths()
        .iter()
        .map(|path| document.resolve(&path.value))
        .collect();
    owners.extend(parts.operations().iter().map(|operation| operation.node));
    owners
        .into_iter()
        .flat_map(|owner| fields::listed(document, owner, PARAMETERS))
        .filter(|parameter| parameter.kind == Kind::Object)
        .filter_map(|parameter| parameter.get("name").filter(|name| name.kind == Kind::String))
        .filter(|name| url_name(&name.text))
        .map(|name| {
            findings::at(
                name,
                "Make sure to review the way this URL is handled to protect against Server Side Request Forgery.",
            )
        })
        .collect()
}

fn url_name(name: &str) -> bool {
    name == "callback"
        || name == "redirect"
        || URL_ENDINGS.iter().any(|ending| name.ends_with(ending))
}

fn parameters_under_paths(document: &OpenApiDocument) -> Vec<&DocNode> {
    document
        .parts()
        .paths()
        .iter()
        .flat_map(|path| parameters(document, document.resolve(&path.value)))
        .collect()
}

/// The children of every `parameters` key at or below `start`.
fn parameters<'a>(document: &'a OpenApiDocument, start: &'a DocNode) -> Vec<&'a DocNode> {
    nodes::resolved(document, start)
        .into_iter()
        .filter(|located| located.key == PARAMETERS)
        .flat_map(|located| located.node.children())
        .map(|child| document.resolve(child))
        .filter(|parameter| parameter.kind == Kind::Object)
        .collect()
}
