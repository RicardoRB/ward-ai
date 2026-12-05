//! The keywords that tie properties to each other: dependencies and the names of properties.
use super::error::SchemaError;
use super::validator::{Dialect, JsonSchemaValidator};
use crate::domain::document::{DocNode, Entry, Kind, parse_doc_node};
use std::collections::HashSet;

pub(super) fn dependent_required(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    let rules = schema.get("dependentRequired");
    let Some(rules) = rules.filter(|node| node.kind == Kind::Object) else {
        return true;
    };
    if validator.dialect != Dialect::Draft2020 {
        return true;
    }
    let mut valid = true;
    for rule in &rules.entries {
        if !rule_holds(validator, data, rule, path) {
            if !validator.all_errors {
                return false;
            }
            valid = false;
        }
    }
    valid
}

/// Whether the properties a present property needs are present; stops at the first miss.
fn rule_holds(
    validator: &mut JsonSchemaValidator,
    data: &DocNode,
    rule: &Entry,
    path: &str,
) -> bool {
    if data.get(&rule.key).is_none() {
        return true;
    }
    let mut valid = true;
    for needed in &rule.value.items {
        if data.get(&needed.text).is_none() {
            let message = format!(
                "must have property {} when property {} is present",
                needed.text, rule.key
            );
            validator.errors.push(SchemaError::about(
                "dependentRequired",
                path,
                message,
                &needed.text,
            ));
            valid = false;
            if !validator.all_errors {
                return false;
            }
        }
    }
    valid
}

pub(super) fn dependent_schemas(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    let rules = schema.get("dependentSchemas");
    let Some(rules) = rules.filter(|node| node.kind == Kind::Object) else {
        return true;
    };
    if validator.dialect != Dialect::Draft2020 {
        return true;
    }
    let mut valid = true;
    for rule in &rules.entries {
        if data.get(&rule.key).is_some() {
            valid &= validator.check(&rule.value, data, path, &mut HashSet::new());
            if !valid && !validator.all_errors {
                return false;
            }
        }
    }
    valid
}

pub(super) fn property_names(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    let Some(rule) = schema.get("propertyNames") else {
        return true;
    };
    if validator.dialect != Dialect::Draft2020 {
        return true;
    }
    let mut valid = true;
    for entry in &data.entries {
        if !validator.check(rule, &name(entry), path, &mut HashSet::new()) {
            validator.errors.push(SchemaError::about(
                "propertyNames",
                path,
                format!("property name '{}' is invalid", entry.key),
                &entry.key,
            ));
            valid = false;
            if !validator.all_errors {
                return false;
            }
        }
    }
    valid
}

/// The key of an entry as the string node a `propertyNames` schema is checked against.
///
/// shortcut: the node is read from the key written as a JSON string, because `NodeData` is not
/// exported by the document module; upgrade to `DocNode::new` when it is.
fn name(entry: &Entry) -> DocNode {
    let mut quoted = String::from("\"");
    for c in entry.key.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            c if u32::from(c) < 0x20 => quoted.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    parse_doc_node(&entry.value.file, &quoted).unwrap_or_else(|_| entry.value.clone())
}

/// Draft 4 `dependencies`: a property list or a schema that applies when a key is there.
pub(super) fn dependencies(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    let rules = schema.get("dependencies");
    let Some(rules) = rules.filter(|node| node.kind == Kind::Object) else {
        return true;
    };
    if validator.dialect != Dialect::Draft4 {
        return true;
    }
    let mut valid = true;
    for rule in &rules.entries {
        if data.get(&rule.key).is_none() {
            continue;
        }
        valid &= if rule.value.kind == Kind::Array {
            needed(validator, rule, data, path)
        } else {
            validator.check(&rule.value, data, path, &mut HashSet::new())
        };
        if !valid && !validator.all_errors {
            return false;
        }
    }
    valid
}

fn needed(validator: &mut JsonSchemaValidator, rule: &Entry, data: &DocNode, path: &str) -> bool {
    let listed = &rule.value.items;
    let Some(first) = listed.iter().find(|item| data.get(&item.text).is_none()) else {
        return true;
    };
    let noun = if listed.len() == 1 { "property" } else { "properties" };
    let all: Vec<&str> = listed.iter().map(|item| item.text.as_str()).collect();
    validator.errors.push(SchemaError::about(
        "dependencies",
        path,
        format!(
            "must have {noun} {} when property {} is present",
            all.join(", "),
            rule.key
        ),
        &first.text,
    ));
    false
}
