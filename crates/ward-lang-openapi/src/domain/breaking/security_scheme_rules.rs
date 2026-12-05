//! The rules about the security schemes under `components`: a type or a field that changed.
use super::{BreakingFinding, BreakingRule, DocumentPair};
use crate::domain::document::{DocNode, Entry, OpenApiDocument};

/// The security scheme rules.
#[must_use]
pub fn rules() -> Vec<BreakingRule> {
    vec![
        scheme("api-security-component-type-changed", &[("type", "type")]),
        scheme("api-security-component-http-scheme-changed", &[("scheme", "http")]),
        scheme("api-security-component-api-key-in-changed", &[("in", "apiKey")]),
        scheme(
            "api-security-component-api-key-name-changed",
            &[("name", "apiKey"), ("in", "apiKey")],
        ),
    ]
}

/// A change of one of the fields of a security scheme of the given type, under `components`.
fn scheme(id: &'static str, fields: &'static [(&'static str, &'static str)]) -> BreakingRule {
    BreakingRule::new(id, move |pair| changed(pair, id, fields))
}

fn changed(
    pair: &DocumentPair,
    id: &str,
    fields: &[(&str, &str)],
) -> Vec<BreakingFinding> {
    let mut findings = Vec::new();
    for before in schemes(&pair.base) {
        let Some(now) = scheme_of(&pair.revision, &before.key) else {
            continue;
        };
        let was = pair.base.resolve(&before.value);
        if fields.iter().any(|(field, kind)| differs(was, &now, field, kind)) {
            let message = format!("the security scheme {} changed", before.key);
            findings.push(BreakingFinding::new(id, message, "", "", &now));
        }
    }
    findings
}

/// Whether `field` differs; a field of a given type counts only if both have it.
fn differs(before: &DocNode, now: &DocNode, field: &str, kind: &str) -> bool {
    let applicable = kind == "type"
        || (before.string("type") == Some(kind) && now.string("type") == Some(kind));
    applicable && before.string(field) != now.string(field)
}

fn schemes(document: &OpenApiDocument) -> Vec<Entry> {
    document.parts().component("securitySchemes").to_vec()
}

fn scheme_of(document: &OpenApiDocument, name: &str) -> Option<DocNode> {
    document
        .parts()
        .component("securitySchemes")
        .iter()
        .find(|entry| entry.key == name)
        .map(|entry| document.resolve(&entry.value).clone())
}
