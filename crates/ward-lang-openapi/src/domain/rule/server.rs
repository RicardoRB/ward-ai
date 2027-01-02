//! The rules about `servers`: they exist, avoid example hosts and trailing slashes.
use super::{OpenApiFinding, findings};
use crate::domain::document::{Kind, OpenApiDocument, View};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("oas3-api-servers", api_servers),
    ("oas3-server-not-example-com", not_example),
    ("oas3-server-trailing-slash", trailing_slash),
];

const SERVERS_MESSAGE: &str = "OpenAPI \"servers\" must be present and non-empty array.";

/// `oas3-api-servers`: `servers` is a non-empty array of objects.
pub(super) fn api_servers(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let Some(servers) = document.get(document.root(), "servers", View::Resolved) else {
        return vec![findings::at(document.root(), SERVERS_MESSAGE)];
    };
    if servers.kind != Kind::Array || servers.items.is_empty() {
        return vec![findings::at(servers, SERVERS_MESSAGE)];
    }
    servers
        .items
        .iter()
        .map(|item| document.resolve(item))
        .filter(|server| server.kind != Kind::Object)
        .map(|server| findings::at(server, SERVERS_MESSAGE))
        .collect()
}

/// `oas3-server-not-example-com`: no server URL points at `example.com`.
pub(super) fn not_example(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    url_findings(
        document,
        |url| url.contains("example.com"),
        "Server URL must not point at example.com.",
    )
}

/// `oas3-server-trailing-slash`: no server URL ends with a slash after a character.
pub(super) fn trailing_slash(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    url_findings(
        document,
        |url| url.ends_with('/') && url.chars().rev().nth(1).is_some_and(|before| before != '\n'),
        "Server URL must not have trailing slash.",
    )
}

fn url_findings(
    document: &OpenApiDocument,
    wrong: impl Fn(&str) -> bool,
    message: &str,
) -> Vec<OpenApiFinding> {
    document
        .parts()
        .servers()
        .iter()
        .filter_map(|server| document.get(server, "url", View::Resolved))
        .filter(|url| url.kind == Kind::String && wrong(&url.text))
        .map(|url| findings::at(url, message))
        .collect()
}
