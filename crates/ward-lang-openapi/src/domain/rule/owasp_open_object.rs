//! The OWASP rules about objects that accept properties their schema does not name.
use super::{OpenApiFinding, fields, findings, nodes};
use crate::domain::document::{DocNode, Kind, OpenApiDocument};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("owasp-api3-2023-constrained-additional-properties", constrained_additional_properties),
    ("owasp-api3-2023-constrained-unevaluated-properties", constrained_unevaluated_properties),
    ("owasp-api3-2023-no-additional-properties", no_additional_properties),
    ("owasp-api3-2023-no-unevaluated-properties", no_unevaluated_properties),
];

const ADDITIONAL: &str = "additionalProperties";
const UNEVALUATED: &str = "unevaluatedProperties";

/// `owasp-api3-2023-no-additional-properties`: in 3.0 an object is closed.
pub(super) fn no_additional_properties(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    if document.is_version31() { Vec::new() } else { open(document, ADDITIONAL, false) }
}

/// `owasp-api3-2023-constrained-additional-properties`: a typed map has a limit.
pub(super) fn constrained_additional_properties(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    if document.is_version31() { Vec::new() } else { open(document, ADDITIONAL, true) }
}

/// `owasp-api3-2023-no-unevaluated-properties`: in 3.1 an object is closed.
pub(super) fn no_unevaluated_properties(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    if document.is_version31() { open(document, UNEVALUATED, false) } else { Vec::new() }
}

/// `owasp-api3-2023-constrained-unevaluated-properties`: a typed map has a limit.
pub(super) fn constrained_unevaluated_properties(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    if document.is_version31() { open(document, UNEVALUATED, true) } else { Vec::new() }
}

/// The objects with a truthy keyword: with `constrained`, those whose value is a schema and that
/// lack `maxProperties`; without it, the keyword itself, which must be falsy.
fn open(document: &OpenApiDocument, keyword: &str, constrained: bool) -> Vec<OpenApiFinding> {
    let mut found = Vec::new();
    for located in nodes::resolved(document, document.root()) {
        let node = located.node;
        let Some(value) = node.get(keyword) else {
            continue;
        };
        if !is_object_type(node) || !fields::truthy(value) {
            continue;
        }
        let literal = value.kind == Kind::Boolean;
        if !constrained {
            found.push(findings::at(
                value,
                format!("If the {keyword} keyword is used it must be set to false."),
            ));
        } else if !literal && node.get("maxProperties").is_none() {
            found.push(findings::at(
                node,
                format!("Objects should not allow unconstrained {keyword}."),
            ));
        }
    }
    found
}

fn is_object_type(node: &DocNode) -> bool {
    node.kind == Kind::Object && node.get("type").is_some_and(|declared| declared.text == "object")
}
