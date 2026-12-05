//! The keywords that read the properties of an object: additional, declared and evaluated.
use super::error::SchemaError;
use super::json_values;
use super::validator::{Dialect, JsonSchemaValidator};
use crate::domain::document::{DocNode, Entry, Kind};
use std::collections::HashSet;
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) fn additional(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
    evaluated: &mut HashSet<String>,
) -> bool {
    let Some(rule) = schema.get("additionalProperties") else {
        return true;
    };
    let mut valid = true;
    for entry in &data.entries {
        if !declared(schema, &entry.key) {
            evaluated.insert(entry.key.clone());
            valid &= extra(validator, rule, entry, path, "additionalProperties");
            if !valid && !validator.all_errors {
                return false;
            }
        }
    }
    valid
}

/// Applies the rule of `additionalProperties` or `unevaluatedProperties`.
fn extra(
    validator: &mut JsonSchemaValidator,
    rule: &DocNode,
    entry: &Entry,
    path: &str,
    keyword: &str,
) -> bool {
    if rule.kind == Kind::Boolean && !json_values::is_true(Some(rule)) {
        let message = if keyword == "additionalProperties" {
            "must NOT have additional properties"
        } else {
            "must NOT have unevaluated properties"
        };
        validator
            .errors
            .push(SchemaError::about(keyword, path, message, &entry.key));
        return false;
    }
    rule.kind != Kind::Object
        || validator.check(
            rule,
            &entry.value,
            &child(path, &entry.key),
            &mut HashSet::new(),
        )
}

fn child(path: &str, key: &str) -> String {
    format!("{path}/{}", json_values::escape(key))
}

/// Whether `properties` or `patternProperties` names the key.
fn declared(schema: &DocNode, key: &str) -> bool {
    schema
        .get("properties")
        .is_some_and(|node| node.get(key).is_some())
        || schema.get("patternProperties").is_some_and(|node| {
            node.entries
                .iter()
                .any(|entry| matches(&entry.key, key))
        })
}

fn matches(expression: &str, key: &str) -> bool {
    JavaRegex::new(expression).is_ok_and(|regex| regex.is_match(key))
}

pub(super) fn properties(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
    evaluated: &mut HashSet<String>,
) -> bool {
    let Some(declared) = schema.get("properties").filter(|node| node.kind == Kind::Object) else {
        return true;
    };
    let mut valid = true;
    for property in &declared.entries {
        if let Some(value) = data.get(&property.key) {
            evaluated.insert(property.key.clone());
            let at = child(path, &property.key);
            valid &= validator.check(&property.value, value, &at, &mut HashSet::new());
            if !valid && !validator.all_errors {
                return false;
            }
        }
    }
    valid
}

pub(super) fn patterns(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
    evaluated: &mut HashSet<String>,
) -> bool {
    let Some(declared) = schema
        .get("patternProperties")
        .filter(|node| node.kind == Kind::Object)
    else {
        return true;
    };
    let mut valid = true;
    for rule in &declared.entries {
        for entry in &data.entries {
            if matches(&rule.key, &entry.key) {
                evaluated.insert(entry.key.clone());
                let at = child(path, &entry.key);
                valid &= validator.check(&rule.value, &entry.value, &at, &mut HashSet::new());
                if !valid && !validator.all_errors {
                    return false;
                }
            }
        }
    }
    valid
}

pub(super) fn unevaluated(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
    evaluated: &mut HashSet<String>,
) -> bool {
    let Some(rule) = schema.get("unevaluatedProperties") else {
        return true;
    };
    if validator.dialect != Dialect::Draft2020 {
        return true;
    }
    let mut valid = true;
    for entry in &data.entries {
        if evaluated.insert(entry.key.clone()) {
            valid &= extra(validator, rule, entry, path, "unevaluatedProperties");
            if !valid && !validator.all_errors {
                return false;
            }
        }
    }
    valid
}
