//! The rule that ties every security requirement to a security scheme.
use super::{OpenApiFinding, fields, findings};
use crate::domain::document::{DocNode, Entry, Kind, OpenApiDocument, View};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("oas3-operation-security-defined", operation_security_defined),
];

const LOCATION: &str = "\"security\" values must match a scheme defined in the ";

/// `oas3-operation-security-defined`: a requirement names a scheme and its scopes.
pub(super) fn operation_security_defined(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut found = Vec::new();
    for requirement in document.parts().security() {
        found.extend(check(document, document.resolve(requirement), "API"));
    }
    for operation in document.parts().operations() {
        for item in fields::listed(document, operation.node, "security") {
            found.extend(check(document, item, "Operation"));
        }
    }
    found
}

fn check(document: &OpenApiDocument, requirement: &DocNode, owner: &str) -> Vec<OpenApiFinding> {
    if !valid(requirement) {
        return Vec::new();
    }
    let schemes = fields::at(document, document.root(), &["components", "securitySchemes"])
        .filter(|node| node.kind == Kind::Object);
    let mut found = Vec::new();
    for entry in &requirement.entries {
        let Some(scheme) = schemes.and_then(|node| node.get(&entry.key)) else {
            found.push(findings::at(
                &entry.value,
                format!("{owner} {LOCATION}\"components.securitySchemes\" object."),
            ));
            continue;
        };
        found.extend(
            entry
                .value
                .items
                .iter()
                .filter(|scope| !scope_defined(document, &scope.text, scheme))
                .map(|scope| {
                    findings::at(scope, format!("\"{}\" must be listed among scopes.", scope.text))
                }),
        );
    }
    found
}

/// Spectral reads only objects whose values are arrays of strings, and not the empty object.
fn valid(requirement: &DocNode) -> bool {
    requirement.kind == Kind::Object
        && !requirement.entries.is_empty()
        && requirement.entries.iter().all(strings)
}

fn strings(entry: &Entry) -> bool {
    entry.value.kind == Kind::Array && entry.value.items.iter().all(|item| item.kind == Kind::String)
}

fn scope_defined(document: &OpenApiDocument, scope: &str, scheme: &DocNode) -> bool {
    let Some(flows) = document
        .get(scheme, "flows", View::Resolved)
        .filter(|flows| flows.kind == Kind::Object)
    else {
        return false;
    };
    flows.children().into_iter().map(|flow| document.resolve(flow)).any(|flow| {
        document
            .get(flow, "scopes", View::Resolved)
            .is_some_and(|scopes| scopes.kind == Kind::Object && scopes.get(scope).is_some())
    })
}
