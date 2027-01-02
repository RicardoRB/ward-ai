//! The rules about the keys of `paths`.
use super::{OpenApiFinding, findings};
use crate::domain::document::OpenApiDocument;
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("path-declarations-must-exist", declarations_must_exist),
    ("path-keys-no-trailing-slash", no_trailing_slash),
    ("path-not-include-query", no_query),
];

/// `path-declarations-must-exist`: no path has an empty `{}` parameter.
pub(super) fn declarations_must_exist(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    keys(
        document,
        |key| key.contains("{}"),
        "Path parameter declarations must not be empty, ex.\"/given/{}\" is invalid.",
    )
}

/// `path-keys-no-trailing-slash`: no path ends with a slash.
pub(super) fn no_trailing_slash(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    keys(
        document,
        |key| key.len() > 1 && key.ends_with('/'),
        "Path must not end with slash.",
    )
}

/// `path-not-include-query`: no path has a query string.
pub(super) fn no_query(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    keys(document, |key| key.contains('?'), "Path must not include query string.")
}

fn keys(
    document: &OpenApiDocument,
    wrong: impl Fn(&str) -> bool,
    message: &str,
) -> Vec<OpenApiFinding> {
    document
        .parts()
        .paths()
        .iter()
        .filter(|path| wrong(&path.key))
        .map(|path| findings::at(document.resolve(&path.value), message))
        .collect()
}
