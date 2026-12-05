//! The keywords of arrays: size, uniqueness and the schemas of the items.
use super::error::SchemaError;
use super::validator::{Dialect, JsonSchemaValidator};
use super::{json_values, types};
use crate::domain::document::{DocNode, Kind};
use std::collections::{HashMap, HashSet};

/// Checks the array keywords in ajv order.
pub(super) fn check(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    chain!(
        validator,
        size(validator, schema, "maxItems", data, path),
        size(validator, schema, "minItems", data, path),
        unique(validator, schema, data, path),
        items(validator, schema, data, path)
    )
}

fn size(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    keyword: &str,
    data: &DocNode,
    path: &str,
) -> bool {
    let Some(limit) = schema.get(keyword).filter(|node| node.kind == Kind::Number) else {
        return true;
    };
    let bound = json_values::number(limit);
    let max = keyword == "maxItems";
    let size = data.items.len() as f64;
    if if max { size <= bound } else { size >= bound } {
        return true;
    }
    validator.errors.push(SchemaError::of(
        keyword,
        path,
        format!(
            "must NOT have {} than {} items",
            if max { "more" } else { "fewer" },
            json_values::show(bound)
        ),
    ));
    false
}

fn unique(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    if !json_values::is_true(schema.get("uniqueItems")) {
        return true;
    }
    let pair = if scalar_items(schema) {
        scalar_duplicate(&data.items)
    } else {
        deep_duplicate(&data.items)
    };
    match pair {
        Some((first, second)) => duplicate(validator, path, first, second),
        None => true,
    }
}

/// The fast path of ajv: walks from the end and reports the earlier index first.
fn scalar_duplicate(items: &[DocNode]) -> Option<(usize, usize)> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for index in (0..items.len()).rev() {
        let item = &items[index];
        let key = json_values::canonical(item, format!("{:?}:{}", item.kind, item.text));
        if let Some(first) = seen.insert(key, index) {
            return Some((first, index));
        }
    }
    None
}

fn deep_duplicate(items: &[DocNode]) -> Option<(usize, usize)> {
    for i in (1..items.len()).rev() {
        for j in (0..i).rev() {
            if json_values::equal(&items[i], &items[j]) {
                return Some((j, i));
            }
        }
    }
    None
}

/// Whether ajv takes its fast path: the items declare only scalar types.
fn scalar_items(schema: &DocNode) -> bool {
    let types = schema
        .get("items")
        .filter(|node| node.kind == Kind::Object)
        .map(types::declared)
        .unwrap_or_default();
    !types.is_empty() && !types.iter().any(|t| t == "object" || t == "array")
}

fn duplicate(
    validator: &mut JsonSchemaValidator,
    path: &str,
    first: usize,
    second: usize,
) -> bool {
    validator.errors.push(SchemaError::of(
        "uniqueItems",
        path,
        format!("must NOT have duplicate items (items ## {first} and {second} are identical)"),
    ));
    false
}

fn items(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    let tuples = validator.dialect == Dialect::Draft2020;
    let prefix = if tuples { schema.get("prefixItems") } else { None };
    let items = schema.get("items");
    let positional: &[DocNode] = match (prefix, items) {
        (Some(prefix), _) => &prefix.items,
        (None, Some(node)) if node.kind == Kind::Array && !tuples => &node.items,
        _ => &[],
    };
    let tuple = !positional.is_empty() || prefix.is_some();
    let mut valid = true;
    for (index, item) in data.items.iter().enumerate() {
        let applicable = positional
            .get(index)
            .or_else(|| rest(schema, items, tuple));
        if let Some(applicable) = applicable {
            let child = format!("{path}/{index}");
            valid &= validator.check(applicable, item, &child, &mut HashSet::new());
            if !valid && !validator.all_errors {
                return false;
            }
        }
    }
    valid
}

/// The schema of the items beyond the positional ones.
fn rest<'a>(schema: &'a DocNode, items: Option<&'a DocNode>, tuple: bool) -> Option<&'a DocNode> {
    if tuple && items.is_some_and(|node| node.kind == Kind::Array) {
        return schema.get("additionalItems");
    }
    items.filter(|node| node.kind != Kind::Array)
}
