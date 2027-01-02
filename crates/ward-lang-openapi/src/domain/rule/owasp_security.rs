//! The OWASP rules about the security requirements of operations.
use super::{OpenApiFinding, fields, findings, json_text};
use crate::domain::document::{DocNode, Kind, OpenApiDocument, Operation, View};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("owasp-api2-2023-read-restricted", read_restricted),
    ("owasp-api2-2023-write-restricted", write_restricted),
    ("owasp-api5-2023-admin-security-unique", admin_security_unique),
];

const SECURITY: &str = "security";

/// `owasp-api2-2023-write-restricted`: a write operation has a security requirement.
pub(super) fn write_restricted(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    restricted(
        document,
        &["post", "put", "patch", "delete"],
        "This write operation is not protected by any security scheme.",
    )
}

/// `owasp-api2-2023-read-restricted`: a read operation has a security requirement.
pub(super) fn read_restricted(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    restricted(
        document,
        &["get", "head"],
        "This read operation is not protected by any security scheme.",
    )
}

fn restricted(document: &OpenApiDocument, methods: &[&str], message: &str) -> Vec<OpenApiFinding> {
    let global = document.get(document.root(), SECURITY, View::Resolved);
    document
        .parts()
        .operations()
        .iter()
        .filter(|operation| methods.contains(&operation.method))
        .filter_map(|operation| {
            let own = document.get(operation.node, SECURITY, View::Resolved);
            let effective = own.or(global);
            if effective.is_some_and(defined) {
                None
            } else {
                Some(findings::at(own.unwrap_or(operation.node), message))
            }
        })
        .collect()
}

/// JavaScript: a security value is missing when it is falsy or an empty array.
fn defined(security: &DocNode) -> bool {
    if security.kind == Kind::Array {
        !security.items.is_empty()
    } else {
        fields::truthy(security)
    }
}

/// `owasp-api5-2023-admin-security-unique`: an admin path has its own security.
pub(super) fn admin_security_unique(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut ordinary: Vec<String> = Vec::new();
    let mut admin: Vec<(&DocNode, &str)> = Vec::new();
    for operation in document.parts().operations() {
        for entry in requirements(document, &operation) {
            if operation.path.contains("/admin") {
                admin.push((entry, operation.path));
            } else {
                ordinary.push(json_text::write(entry));
            }
        }
    }
    admin
        .into_iter()
        .filter(|(entry, _)| ordinary.contains(&json_text::write(entry)))
        .map(|(entry, path)| {
            findings::at(
                entry,
                format!("Admin endpoint {path} has the same security requirement as a non-admin endpoint."),
            )
        })
        .collect()
}

/// The object or array requirements of the operation's own `security`.
fn requirements<'a>(document: &'a OpenApiDocument, operation: &Operation<'a>) -> Vec<&'a DocNode> {
    document
        .get(operation.node, SECURITY, View::Resolved)
        .filter(|security| security.kind == Kind::Array)
        .map(|security| {
            security
                .items
                .iter()
                .filter(|entry| entry.kind == Kind::Object || entry.kind == Kind::Array)
                .collect()
        })
        .unwrap_or_default()
}
