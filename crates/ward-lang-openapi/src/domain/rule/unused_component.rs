//! The rule that finds a reusable component nothing refers to.
use super::{OpenApiFinding, findings, nodes};
use crate::domain::document::{DocNode, OpenApiDocument};
use std::collections::HashSet;
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("oas3-unused-component", unused),
];

const SECTIONS: [&str; 8] = [
    "schemas",
    "responses",
    "parameters",
    "examples",
    "requestBodies",
    "headers",
    "links",
    "callbacks",
];

/// `oas3-unused-component`: a component is the target of some `$ref`.
pub(super) fn unused(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut targets: HashSet<String> = HashSet::new();
    for file in document.files().values() {
        for located in nodes::raw(file) {
            if let Some(target) = document.target(located.node)
                && !within(located.node, target)
            {
                targets.insert(place(target));
            }
        }
    }
    SECTIONS
        .iter()
        .flat_map(|section| document.parts().component(section))
        .filter(|component| !targets.contains(&place(&component.value)))
        .map(|component| {
            findings::at(&component.value, "Potentially unused component has been detected.")
        })
        .collect()
}

fn place(node: &DocNode) -> String {
    format!("{}#{}", node.file, node.pointer)
}

/// Tells whether the reference is written inside the component it points at.
fn within(reference: &DocNode, target: &DocNode) -> bool {
    reference.file == target.file
        && (reference.pointer == target.pointer
            || reference.pointer.starts_with(&format!("{}/", target.pointer)))
}
