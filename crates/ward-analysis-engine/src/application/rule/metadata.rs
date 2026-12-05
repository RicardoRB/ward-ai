//! The `category`, `presets`, `options` and `min-java-release` keys of a rule row. Every problem is
//! a message that the caller attaches to the rule file.
use crate::domain::rule::{RuleOption, RuleOptionType, RulePreset};
use std::collections::BTreeSet;
use toml::{Table, Value};

const OPTION_KEYS: [&str; 5] = ["type", "min", "max", "values", "parameter"];

/// The lowest Java release the row names, or 0 when it names none.
pub fn min_java_release(row: &Table) -> Result<u32, String> {
    let Some(value) = row.get("min-java-release") else {
        return Ok(0);
    };
    match value {
        Value::Integer(release) if *release >= 1 => u32::try_from(*release)
            .map_err(|_| "'min-java-release' must be a positive integer".to_owned()),
        _ => Err("'min-java-release' must be a positive integer".to_owned()),
    }
}

/// The category, or the empty text when the row has none.
pub fn category(row: &Table) -> Result<String, String> {
    match row.get("category") {
        None => Ok(String::new()),
        Some(Value::String(text)) if !text.trim().is_empty() => Ok(text.clone()),
        Some(_) => Err("'category' must be a non-blank string".to_owned()),
    }
}

/// The presets the row lists.
pub fn presets(row: &Table) -> Result<BTreeSet<RulePreset>, String> {
    strings(row, "presets")?
        .into_iter()
        .map(|key| {
            RulePreset::by_key(&key)
                .filter(|p| *p != RulePreset::None && *p != RulePreset::Agent)
                .ok_or_else(|| format!("'presets' value '{key}' is not standard or strict"))
        })
        .collect()
}

/// The options the row declares, in the order of its table.
pub fn options(row: &Table) -> Result<Vec<RuleOption>, String> {
    let Some(value) = row.get("options") else {
        return Ok(Vec::new());
    };
    let Value::Table(table) = value else {
        return Err("'options' must be a table".to_owned());
    };
    table
        .iter()
        .map(|(name, value)| option(name, value))
        .collect()
}

fn option(name: &str, value: &Value) -> Result<RuleOption, String> {
    let where_ = format!("options.{name}");
    let Value::Table(table) = value else {
        return Err(format!("'{where_}' must be a table"));
    };
    if let Some(key) = table.keys().find(|k| !OPTION_KEYS.contains(&k.as_str())) {
        return Err(format!("'{where_}.{key}' is not a declaration key"));
    }
    let kind = match table.get("type") {
        Some(Value::String(key)) => RuleOptionType::by_key(key),
        _ => None,
    }
    .ok_or_else(|| format!("'{where_}.type' is not a known type"))?;
    let parameter = match table.get("parameter") {
        Some(Value::String(text)) => Some(text.as_str()),
        _ => None,
    };
    let range = (
        number(table, "min", &where_)?.unwrap_or(i64::MIN),
        number(table, "max", &where_)?.unwrap_or(i64::MAX),
    );
    RuleOption::declared(name, kind, parameter, range, strings(table, "values")?)
        .map_err(|error| error.to_string())
}

fn number(table: &Table, key: &str, where_: &str) -> Result<Option<i64>, String> {
    match table.get(key) {
        None => Ok(None),
        Some(Value::Integer(value)) => Ok(Some(*value)),
        Some(_) => Err(format!("'{where_}.{key}' must be an integer")),
    }
}

fn strings(table: &Table, key: &str) -> Result<Vec<String>, String> {
    let message = || format!("'{key}' must be a list of strings");
    match table.get(key) {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned).ok_or_else(message))
            .collect(),
        Some(_) => Err(message()),
    }
}
