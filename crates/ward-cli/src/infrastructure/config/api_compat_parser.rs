//! The keys of an `api-compat` check: `base`, `include` and `modules`.

use crate::domain::config::WardError;
use toml::{Table, Value};
use ward_native_gates::domain::api_compat::ApiCompatOptions;

pub fn parse(at: &str, gate_type: &str, gate: &Table) -> Result<ApiCompatOptions, WardError> {
    if gate_type != "api-compat" {
        return Ok(ApiCompatOptions::default());
    }
    Ok(ApiCompatOptions { base: base(at, gate)?, include: strings(at, gate, "include")?, modules: strings(at, gate, "modules")? })
}

fn base(at: &str, gate: &Table) -> Result<Option<String>, WardError> {
    let Some(value) = gate.get("base") else { return Ok(None) };
    match value.as_str().map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => Ok(Some(text.to_owned())),
        None => Err(WardError::new(format!("'{at}.base' must be a non-blank string"))),
    }
}

fn strings(at: &str, gate: &Table, option: &str) -> Result<Vec<String>, WardError> {
    let Some(value) = gate.get(option) else { return Ok(Vec::new()) };
    let message = format!("'{at}.{option}' must be a non-empty array of non-blank strings");
    let Some(items) = value.as_array().filter(|items| !items.is_empty()) else {
        return Err(WardError::new(message));
    };
    items
        .iter()
        .map(|item| match item {
            Value::String(text) if !text.trim().is_empty() => Ok(text.trim().to_owned()),
            _ => Err(WardError::new(message.clone())),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> Table {
        text.parse().unwrap_or_default()
    }

    #[test]
    fn the_three_keys_are_read_and_trimmed() {
        let gate = table("base = \" v1.0.0 \"\ninclude = [\"p\", \" q \"]\nmodules = [\"core\"]\n");
        let found = parse("checks.api-compat", "api-compat", &gate);
        assert_eq!(found, Ok(ApiCompatOptions { base: Some("v1.0.0".to_owned()), include: vec!["p".to_owned(), "q".to_owned()], modules: vec!["core".to_owned()] }));
    }

    #[test]
    fn other_checks_and_missing_keys_give_the_defaults() {
        assert_eq!(parse("a", "license", &table("base = 1")), Ok(ApiCompatOptions::default()));
        assert_eq!(parse("a", "api-compat", &table("")), Ok(ApiCompatOptions::default()));
    }

    #[test]
    fn a_blank_base_and_a_bad_list_are_refused() {
        let blank = parse("checks.x", "api-compat", &table("base = \"  \""));
        assert_eq!(blank, Err(WardError::new("'checks.x.base' must be a non-blank string")));
        for gate in ["include = []", "include = \"p\"", "modules = [\"\"]", "include = [1]"] {
            assert!(parse("checks.x", "api-compat", &table(gate)).is_err(), "{gate}");
        }
    }
}
