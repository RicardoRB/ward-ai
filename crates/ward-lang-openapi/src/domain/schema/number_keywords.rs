//! The keywords of numbers: bounds, exclusive bounds of draft 4, and `multipleOf`.
use super::error::SchemaError;
use super::validator::{Dialect, JsonSchemaValidator};
use super::json_values;
use crate::domain::document::{DocNode, Kind};

pub(super) fn check(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    data: &DocNode,
    path: &str,
) -> bool {
    let value = json_values::number(data);
    let draft4 = validator.dialect == Dialect::Draft4;
    chain!(
        validator,
        bound(validator, schema, "maximum", value, path),
        bound(validator, schema, "minimum", value, path),
        draft4 || bound(validator, schema, "exclusiveMaximum", value, path),
        draft4 || bound(validator, schema, "exclusiveMinimum", value, path),
        multiple_of(validator, schema, value, path)
    )
}

fn bound(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    keyword: &str,
    value: f64,
    path: &str,
) -> bool {
    let Some(limit) = schema.get(keyword).filter(|node| node.kind == Kind::Number) else {
        return true;
    };
    let upper = keyword.ends_with("aximum");
    let exclusive = exclusive(validator, schema, keyword, upper);
    let bound = json_values::number(limit);
    if holds(upper, exclusive, value, bound) {
        return true;
    }
    let comparison = format!(
        "{}{}",
        if upper { "<" } else { ">" },
        if exclusive { "" } else { "=" }
    );
    validator.errors.push(SchemaError::of(
        keyword,
        path,
        format!("must be {comparison} {}", json_values::show(bound)),
    ));
    false
}

fn exclusive(
    validator: &JsonSchemaValidator,
    schema: &DocNode,
    keyword: &str,
    upper: bool,
) -> bool {
    let flag = if upper { "exclusiveMaximum" } else { "exclusiveMinimum" };
    keyword.starts_with("exclusive")
        || (validator.dialect == Dialect::Draft4 && json_values::is_true(schema.get(flag)))
}

fn holds(upper: bool, exclusive: bool, value: f64, bound: f64) -> bool {
    match (upper, exclusive) {
        (true, true) => value < bound,
        (true, false) => value <= bound,
        (false, true) => value > bound,
        (false, false) => value >= bound,
    }
}

fn multiple_of(
    validator: &mut JsonSchemaValidator,
    schema: &DocNode,
    value: f64,
    path: &str,
) -> bool {
    let Some(factor) = schema.get("multipleOf").filter(|node| node.kind == Kind::Number) else {
        return true;
    };
    let divisor = json_values::number(factor);
    let quotient = value / divisor;
    if divisor != 0.0 && quotient.total_cmp(&quotient.round_ties_even()).is_eq() {
        return true;
    }
    validator.errors.push(SchemaError::of(
        "multipleOf",
        path,
        format!("must be multiple of {}", json_values::show(divisor)),
    ));
    false
}
