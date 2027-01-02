//! The OWASP rules about the `servers` of a document.
use super::{OpenApiFinding, findings, nodes};
use crate::domain::document::{DocNode, Kind, OpenApiDocument, View};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("owasp-api8-2023-no-server-http", no_server_http),
    ("owasp-api9-2023-inventory-access", inventory_access),
    ("owasp-api9-2023-inventory-environment", inventory_environment),
];

const ENVIRONMENTS: [&str; 8] =
    ["local", "sandbox", "alpha", "beta", "test", "stag", "prod", "next"];

/// `owasp-api8-2023-no-server-http`: no server URL starts with `http:`.
pub(super) fn no_server_http(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let Some(servers) = document.get(document.root(), "servers", View::Resolved) else {
        return Vec::new();
    };
    nodes::resolved(document, servers)
        .into_iter()
        .filter(|located| {
            located.key == "url"
                && located.node.kind == Kind::String
                && located.node.text.starts_with("http:")
        })
        .map(|located| {
            findings::at(
                located.node,
                "Server URLs must not use http://. Use https:// or wss:// instead.",
            )
        })
        .collect()
}

/// `owasp-api9-2023-inventory-access`: a server declares `x-internal`.
pub(super) fn inventory_access(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    document
        .parts()
        .servers()
        .iter()
        .enumerate()
        .map(|(index, item)| (index, document.resolve(item)))
        .filter(|(_, server)| server.kind == Kind::Object && server.get("x-internal").is_none())
        .map(|(index, server)| {
            findings::at(
                server,
                format!(
                    "Declare intended audience of every server by defining servers[{index}].x-internal as true/false."
                ),
            )
        })
        .collect()
}

/// `owasp-api9-2023-inventory-environment`: a server description names its environment.
pub(super) fn inventory_environment(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    document
        .parts()
        .servers()
        .iter()
        .map(|server| document.resolve(server))
        .filter(|server| server.kind == Kind::Object)
        .filter_map(|server| server.get("description"))
        .filter(|description| description.kind == Kind::String && !names_environment(description))
        .map(|description| {
            findings::at(
                description,
                "Declare intended environment in server descriptions using terms like local, staging, production.",
            )
        })
        .collect()
}

fn names_environment(description: &DocNode) -> bool {
    let lower = description.text.to_ascii_lowercase();
    ENVIRONMENTS.iter().any(|word| lower.contains(word))
}
