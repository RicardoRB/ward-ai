//! The rule that wants a description on every parameter.
use super::{OpenApiFinding, fields};
use crate::domain::document::{DocNode, Kind, OpenApiDocument};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("oas3-parameter-description", parameter),
];

const PARAMETERS: &str = "parameters";

/// `oas3-parameter-description`: a parameter of a path item, an operation or the components.
pub(super) fn parameter(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let parts = document.parts();
    let mut owners: Vec<&DocNode> = parts
        .paths()
        .iter()
        .map(|path| document.resolve(&path.value))
        .collect();
    owners.extend(parts.operations().iter().map(|operation| operation.node));
    let mut parameters: Vec<&DocNode> = owners
        .into_iter()
        .flat_map(|owner| fields::listed(document, owner, PARAMETERS))
        .collect();
    parameters.extend(
        parts
            .component(PARAMETERS)
            .iter()
            .map(|entry| document.resolve(&entry.value)),
    );
    parameters
        .into_iter()
        .filter(|parameter| {
            parameter.kind == Kind::Object && parameter.get("in").is_some_and(fields::truthy)
        })
        .flat_map(|parameter| {
            fields::require_truthy(
                document,
                parameter,
                "Parameter objects must have \"description\".",
                &["description"],
            )
        })
        .collect()
}
