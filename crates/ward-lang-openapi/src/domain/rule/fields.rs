//! How Spectral reads a field of an object and where it reports a result about it.
use super::{OpenApiFinding, findings};
use crate::domain::document::{DocNode, Kind, OpenApiDocument, View};

/// JavaScript truthiness of a scalar; an object and an array are always truthy.
pub(super) fn truthy(node: &DocNode) -> bool {
    match node.kind {
        Kind::String => !node.text.is_empty(),
        Kind::Number => !matches!(node.text.parse::<f64>(), Ok(number) if number == 0.0),
        Kind::Boolean => node.text == "true",
        Kind::Null => false,
        Kind::Object | Kind::Array => true,
    }
}

/// The field at `path` below `base` in the resolved view, if every step exists.
pub(super) fn at<'a>(
    document: &'a OpenApiDocument,
    base: &'a DocNode,
    path: &[&str],
) -> Option<&'a DocNode> {
    path.iter().try_fold(document.resolve(base), |current, key| {
        document.get(current, key, View::Resolved)
    })
}

/// The resolved items of the array at `key` of `owner`; empty when it is missing or not an array.
pub(super) fn listed<'a>(
    document: &'a OpenApiDocument,
    owner: &'a DocNode,
    key: &str,
) -> Vec<&'a DocNode> {
    document
        .get(owner, key, View::Resolved)
        .filter(|list| list.kind == Kind::Array)
        .map(|list| list.items.iter().map(|item| document.resolve(item)).collect())
        .unwrap_or_default()
}

/// The finding of Spectral's `truthy` on the field at `path` of `base`: it points at the field when
/// it is falsy and at the deepest part of the path that exists when the field is missing.
pub(super) fn require_truthy(
    document: &OpenApiDocument,
    base: &DocNode,
    message: &str,
    path: &[&str],
) -> Vec<OpenApiFinding> {
    let mut current = document.resolve(base);
    if current.is_scalar() && current.kind != Kind::Null {
        return if truthy(current) {
            Vec::new()
        } else {
            vec![findings::at(current, message)]
        };
    }
    let mut reached = 0;
    for key in path {
        let Some(next) = document.get(current, key, View::Resolved) else {
            break;
        };
        current = next;
        reached += 1;
    }
    if reached == path.len() && truthy(current) {
        Vec::new()
    } else {
        vec![findings::at(current, message)]
    }
}
