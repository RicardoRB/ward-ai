//! The rules about `enum`: no repeated value, and every value of the declared type.
use super::{OpenApiFinding, doc_equality, findings, javascript, nodes};
use crate::domain::document::{DocNode, Kind, OpenApiDocument};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("duplicated-entry-in-enum", duplicated),
    ("typed-enum", typed),
];

const ENUM: &str = "enum";

/// `duplicated-entry-in-enum`: an `enum` lists no value twice.
pub(super) fn duplicated(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    nodes::resolved(document, document.root())
        .into_iter()
        .filter(|located| located.key != "properties")
        .filter_map(|located| located.node.get(ENUM).filter(|values| values.kind == Kind::Array))
        .filter_map(|values| duplicate(values).map(|pair| (values, pair)))
        .map(|(values, pair)| {
            findings::at(
                values,
                format!("\"enum\" property must not have duplicate items (items ## {pair} are identical)"),
            )
        })
        .collect()
}

/// The items `"j and i"` ajv names for the first repeat, searching from the last item.
fn duplicate(values: &DocNode) -> Option<String> {
    let items = &values.items;
    (1..items.len()).rev().find_map(|i| {
        (0..i)
            .rev()
            .find(|&j| doc_equality::same(&items[i], &items[j]))
            .map(|j| format!("{j} and {i}"))
    })
}

/// `typed-enum`: every value of an `enum` has the declared `type`.
pub(super) fn typed(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut found = Vec::new();
    for located in nodes::resolved(document, document.root()) {
        let node = located.node;
        let values = node.get(ENUM).filter(|values| values.kind == Kind::Array);
        if let (Some(values), Some(types)) = (values, types(document, node)) {
            found.extend(mismatches(values, &types));
        }
    }
    found
}

/// The declared types of a schema, with `null` added by `nullable` in 3.0.
fn types(document: &OpenApiDocument, node: &DocNode) -> Option<Vec<String>> {
    let declared = node.get("type")?;
    let mut types: Vec<String> = match declared.kind {
        Kind::String => vec![declared.text.clone()],
        Kind::Array if declared.items.iter().all(|item| item.kind == Kind::String) => {
            declared.items.iter().map(|item| item.text.clone()).collect()
        }
        _ => return None,
    };
    let nullable = node.get("nullable").is_some_and(|flag| flag.text == "true");
    if nullable && !document.is_version31() {
        types.push("null".to_owned());
    }
    Some(types)
}

fn mismatches(values: &DocNode, types: &[String]) -> Vec<OpenApiFinding> {
    let integer = types.iter().any(|name| name == "integer");
    let shown = types.join(",");
    values
        .items
        .iter()
        .filter(|value| !types.iter().any(|name| name == javascript::type_of(value, integer)))
        .map(|value| {
            findings::at(
                value,
                format!("Enum value {} must be \"{shown}\".", javascript::print(value)),
            )
        })
        .collect()
}
