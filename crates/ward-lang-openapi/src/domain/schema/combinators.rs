//! The keywords that need no type of data: const, enum, not, anyOf, oneOf, allOf and if.
use super::error::SchemaError;
use super::json_values;
use super::validator::JsonSchemaValidator;
use crate::domain::document::{DocNode, Kind};
use std::collections::HashSet;

/// Runs them in the order ajv does.
pub(super) fn check(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
    evaluated: &mut HashSet<String>,
) -> bool {
    chain!(
        validator,
        constant(validator, schema, data, path),
        enumeration(validator, schema, data, path),
        not(validator, schema, data, path),
        any_of(validator, schema, data, path, evaluated),
        one_of(validator, schema, data, path, evaluated),
        all_of(validator, schema, data, path, evaluated),
        conditional(validator, schema, data, path, evaluated)
    )
}

fn constant(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    match schema.get("const") {
        Some(expected) if !json_values::equal(expected, data) => {
            validator
                .errors
                .push(SchemaError::of("const", path, "must be equal to constant"));
            false
        }
        _ => true,
    }
}

fn enumeration(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    let Some(allowed) = schema.get("enum").filter(|node| node.kind == Kind::Array) else {
        return true;
    };
    if allowed.items.iter().any(|item| json_values::equal(item, data)) {
        return true;
    }
    validator.errors.push(SchemaError {
        allowed: allowed.items.clone(),
        ..SchemaError::of("enum", path, "must be equal to one of the allowed values")
    });
    false
}

fn not(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    let Some(inner) = schema.get("not") else {
        return true;
    };
    let before = validator.errors.len();
    validator.not_depth += 1;
    let passes = validator.check(inner, data, path, &mut HashSet::new());
    validator.not_depth -= 1;
    validator.errors.truncate(before);
    if !passes {
        return true;
    }
    validator
        .errors
        .push(SchemaError::of("not", path, "must NOT be valid"));
    false
}

fn any_of(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
    evaluated: &mut HashSet<String>,
) -> bool {
    let Some(branches) = schema.get("anyOf").filter(|node| node.kind == Kind::Array) else {
        return true;
    };
    let before = validator.errors.len();
    let mut passed = false;
    for branch in &branches.items {
        let mut own = HashSet::new();
        if validator.check(branch, data, path, &mut own) {
            passed = true;
            evaluated.extend(own);
            if !validator.all_errors {
                break;
            }
        }
    }
    if passed {
        validator.errors.truncate(before);
        return true;
    }
    validator.errors.push(SchemaError {
        combinator_unmatched: true,
        ..SchemaError::of("anyOf", path, "must match a schema in anyOf")
    });
    false
}

fn one_of(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
    evaluated: &mut HashSet<String>,
) -> bool {
    let Some(branches) = schema.get("oneOf").filter(|node| node.kind == Kind::Array) else {
        return true;
    };
    let before = validator.errors.len();
    let mut passing: Vec<HashSet<String>> = Vec::new();
    for branch in &branches.items {
        let mut own = HashSet::new();
        if validator.check(branch, data, path, &mut own) {
            passing.push(own);
        }
    }
    if passing.len() == 1 {
        validator.errors.truncate(before);
        evaluated.extend(passing.remove(0));
        return true;
    }
    validator.errors.push(SchemaError {
        combinator_unmatched: passing.is_empty(),
        ..SchemaError::of("oneOf", path, "must match exactly one schema in oneOf")
    });
    false
}

fn all_of(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
    evaluated: &mut HashSet<String>,
) -> bool {
    let Some(branches) = schema.get("allOf").filter(|node| node.kind == Kind::Array) else {
        return true;
    };
    let mut valid = true;
    for branch in &branches.items {
        valid &= validator.check(branch, data, path, evaluated);
        if !valid && !validator.all_errors {
            return false;
        }
    }
    valid
}

fn conditional(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
    evaluated: &mut HashSet<String>,
) -> bool {
    let Some(condition) = schema.get("if") else {
        return true;
    };
    let before = validator.errors.len();
    let mut own = HashSet::new();
    let holds = validator.check(condition, data, path, &mut own);
    validator.errors.truncate(before);
    let branch = if holds { "then" } else { "else" };
    if holds {
        evaluated.extend(own);
    }
    let Some(chosen) = schema.get(branch) else {
        return true;
    };
    let mut read = HashSet::new();
    if validator.check(chosen, data, path, &mut read) {
        evaluated.extend(read);
        return true;
    }
    validator.errors.push(SchemaError::of(
        "if",
        path,
        format!("must match \"{branch}\" schema"),
    ));
    false
}
